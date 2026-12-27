//! One Wayland layer, one event reader, and a separate socket for Sway snapshots.
use super::{DesktopEvent, Rect, Wake};
use crate::AppResult;
use rustix::event::{PollFd, PollFlags, poll};
use serde_json::Value;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
};
use std::{
    io::{Read, Write},
    net::Shutdown,
    os::{fd::AsFd, unix::net::UnixStream},
    ptr::NonNull,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, EventQueue, Proxy, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output::Transform, wl_output::WlOutput, wl_surface::WlSurface},
};
use wgpu::rwh::{
    HasWindowHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
};

const IPC_GET_TREE: u32 = 4;
const IPC_GET_OUTPUTS: u32 = 3;
const IPC_SUBSCRIBE: u32 = 2;
const IPC_EVENT_MASK: u32 = 1 << 31;
const IPC_TIMEOUT: Duration = Duration::from_millis(500);

pub(super) struct Native {
    target: String,
    layer: LayerSurface,
    connection: Connection,
    requests: UnixStream,
    size: Arc<Mutex<[u32; 2]>>,
    stop: UnixStream,
    watcher: Option<JoinHandle<()>>,
    pub(super) next_check: Option<Instant>,
}

impl Native {
    pub(super) fn attach(
        _: &dyn HasWindowHandle,
        wake: Wake,
        target: Option<&str>,
    ) -> AppResult<Self> {
        let path =
            std::env::var_os("SWAYSOCK").ok_or("SWAYSOCK is missing, Sway IPC is required")?;
        let connect = || -> AppResult<UnixStream> {
            let socket = UnixStream::connect(&path)?;
            socket.set_read_timeout(Some(IPC_TIMEOUT))?;
            socket.set_write_timeout(Some(IPC_TIMEOUT))?;
            Ok(socket)
        };
        let mut events = connect()?;
        let mut requests = connect()?;
        let subscribed = ipc_request(
            &mut events,
            IPC_SUBSCRIBE,
            br#"["window","workspace","output"]"#,
        )?;
        if subscribed["success"] != true {
            return Err("Sway refused the window, workspace and output subscription".into());
        }
        let outputs = ipc_request(&mut requests, IPC_GET_OUTPUTS, &[])?;
        let target = select_output(&outputs, target)
            .ok_or("Sway target output is inactive")?
            .to_owned();
        let connection = Connection::connect_to_env()?;
        let cancel_init = UnixStream::from(connection.as_fd().try_clone_to_owned()?);
        let (stop, shutdown) = UnixStream::pair()?;
        let size = Arc::new(Mutex::new([0, 0]));
        let (tx, rx) = mpsc::sync_channel(1);
        let watcher = {
            let connection = connection.clone();
            let target = target.clone();
            let size = size.clone();
            thread::Builder::new()
                .name("liver-sway".into())
                .spawn(move || {
                    let result = (|| -> AppResult<()> {
                        let (mut queue, mut state, layer) = create_layer(&connection, &target)?;
                        if !pump(&mut queue, &mut state, &shutdown, &mut events, || {})? {
                            return Err("Sway closed the layer before configure".into());
                        }
                        *size.lock().unwrap() = state.pixels()?;
                        if tx.send(Ok(layer)).is_err() {
                            return Ok(());
                        }
                        while pump(&mut queue, &mut state, &shutdown, &mut events, || wake())? {
                            let previous = *size.lock().unwrap();
                            let current = state.pixels()?;
                            if previous != current {
                                *size.lock().unwrap() = current;
                                wake();
                            }
                        }
                        Ok(())
                    })();
                    if let Err(error) = result {
                        // Before configure this reports the actual attach error to the waiter.
                        if tx.try_send(Err(error.to_string())).is_err() {
                            eprintln!("LiveR Sway connection lost: {error}");
                        }
                    }
                    *size.lock().unwrap() = [0, 0];
                    wake();
                })?
        };
        let layer = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(layer)) => layer,
            failure => {
                // Interrupt even a stalled initial registry roundtrip before joining.
                let _ = cancel_init.shutdown(Shutdown::Both);
                let _ = stop.shutdown(Shutdown::Both);
                let _ = watcher.join();
                return Err(match failure {
                    Ok(Err(message)) => message.into(),
                    _ => "Wayland layer-shell configure timed out".into(),
                });
            }
        };
        Ok(Self {
            target,
            layer,
            connection,
            requests,
            size,
            stop,
            watcher: Some(watcher),
            next_check: None,
        })
    }

    pub(super) fn target(&self) -> &str {
        &self.target
    }

    pub(super) fn handles(&self) -> AppResult<(RawDisplayHandle, RawWindowHandle)> {
        let display = NonNull::new(self.connection.backend().display_ptr().cast())
            .ok_or("missing Wayland display")?;
        let surface = NonNull::new(self.layer.wl_surface().id().as_ptr().cast())
            .ok_or("missing Wayland surface")?;
        Ok((
            RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display)),
            RawWindowHandle::Wayland(WaylandWindowHandle::new(surface)),
        ))
    }

    pub(super) fn size(&self) -> [u32; 2] {
        *self.size.lock().unwrap()
    }

    pub(super) fn refresh(&mut self) -> AppResult<DesktopEvent> {
        if self.size().contains(&0) {
            return Ok(DesktopEvent::TargetLost);
        }
        let outputs = ipc_request(&mut self.requests, IPC_GET_OUTPUTS, &[])?;
        let Some(output) = outputs.as_array().and_then(|all| {
            all.iter()
                .find(|o| o["active"] == true && o["name"] == self.target)
        }) else {
            return Ok(DesktopEvent::TargetLost);
        };
        let target = rect(output).ok_or("invalid Sway output rectangle")?;
        let tree = ipc_request(&mut self.requests, IPC_GET_TREE, &[])?;
        if tree["type"] != "root" {
            return Err("Sway returned an invalid tree".into());
        }
        let (event, track_geometry) = foreground(&tree, &self.target, target);
        // Sway 1.10 does not emit a window event for every move or resize.
        self.next_check = track_geometry.then(|| Instant::now() + Duration::from_millis(500));
        Ok(event)
    }

    pub(super) fn show(&mut self) -> AppResult<()> {
        // Presenting the first buffer maps a configured layer surface.
        self.connection.flush()?;
        Ok(())
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        let _ = self.stop.shutdown(Shutdown::Both);
        if let Some(watcher) = self.watcher.take() {
            let _ = watcher.join();
        }
    }
}

struct LayerState {
    registry: RegistryState,
    outputs: OutputState,
    output: Option<WlOutput>,
    scale: i32,
    logical: Option<[u32; 2]>,
    closed: bool,
}

impl LayerState {
    fn pixels(&self) -> AppResult<[u32; 2]> {
        let [w, h] = self.logical.ok_or("layer is not configured")?;
        let scale = self.scale as u32;
        match (w.checked_mul(scale), h.checked_mul(scale)) {
            (Some(width), Some(height)) if width > 0 && height > 0 => Ok([width, height]),
            _ => Err("invalid layer size or scale".into()),
        }
    }
}

impl CompositorHandler for LayerState {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &WlSurface,
        factor: i32,
    ) {
        self.scale = factor.max(1);
        surface.set_buffer_scale(self.scale);
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
}

impl OutputHandler for LayerState {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        if self.output.as_ref() == Some(&output) {
            self.closed = true;
        }
    }
}

impl LayerShellHandler for LayerState {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        // Smithay acknowledges the configure serial before invoking this callback.
        self.logical = Some(configure.new_size.into());
    }
}

impl ProvidesRegistryState for LayerState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_registry!(LayerState);
delegate_compositor!(LayerState);
delegate_output!(LayerState);
delegate_layer!(LayerState);

fn create_layer(
    conn: &Connection,
    target: &str,
) -> AppResult<(EventQueue<LayerState>, LayerState, LayerSurface)> {
    let (globals, mut queue) = registry_queue_init(conn)?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh)?;
    let shell = LayerShell::bind(&globals, &qh)
        .map_err(|e| format!("zwlr_layer_shell_v1 unavailable: {e}"))?;
    let mut state = LayerState {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        output: None,
        scale: 1,
        logical: None,
        closed: false,
    };
    queue.roundtrip(&mut state)?;
    let (output, scale) = state
        .outputs
        .outputs()
        .find_map(|output| {
            let info = state.outputs.info(&output)?;
            (info.name.as_deref() == Some(target)).then_some((output, info.scale_factor))
        })
        .ok_or("Sway target not advertised by Wayland")?;
    let layer = shell.create_layer_surface(
        &qh,
        compositor.create_surface(&qh),
        Layer::Bottom,
        Some("liver"),
        Some(&output),
    );
    state.output = Some(output);
    state.scale = scale.max(1);
    layer
        .set_buffer_scale(state.scale as u32)
        .map_err(|_| "Wayland buffer scale unavailable")?;
    let input = Region::new(&compositor)?;
    layer.set_input_region(Some(input.wl_region()));
    layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(0, 0);
    layer.commit();
    queue.flush()?;
    Ok((queue, state, layer))
}

// Block until a configure, IPC event, disconnect or explicit shutdown.
fn pump(
    queue: &mut EventQueue<LayerState>,
    state: &mut LayerState,
    stop: &UnixStream,
    events: &mut UnixStream,
    wake: impl Fn(),
) -> AppResult<bool> {
    let configuring = state.logical.is_none();
    loop {
        queue.dispatch_pending(state)?;
        if state.closed {
            return Ok(false);
        }
        queue.flush()?;
        if configuring && state.logical.is_some() {
            return Ok(true);
        }
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let fd = guard.connection_fd();
        let mut fds = [
            PollFd::new(&fd, PollFlags::IN),
            PollFd::new(stop, PollFlags::IN),
            PollFd::new(events, PollFlags::IN),
        ];
        match poll(&mut fds, None) {
            Err(rustix::io::Errno::INTR) => continue,
            other => {
                other?;
            }
        }
        if !fds[1].revents().is_empty() {
            return Ok(false);
        }
        let ipc_ready = !fds[2].revents().is_empty();
        if !fds[0].revents().is_empty() {
            guard.read()?;
            queue.dispatch_pending(state)?;
            queue.flush()?;
            if state.closed {
                return Ok(false);
            }
        } else {
            drop(guard);
        }
        if ipc_ready && needs_snapshot(&read_frame(events, None)?) {
            wake();
        }
        if state.logical.is_some() {
            return Ok(true);
        }
    }
}

fn needs_snapshot(payload: &[u8]) -> bool {
    // A game may update its FPS in the title every frame without changing focus or size.
    !serde_json::from_slice::<Value>(payload).is_ok_and(|event| event["change"] == "title")
}

fn read_frame(stream: &mut UnixStream, response: Option<u32>) -> AppResult<Vec<u8>> {
    let mut header = [0u8; 14];
    stream.read_exact(&mut header)?;
    if &header[..6] != b"i3-ipc" {
        return Err("invalid Sway IPC header".into());
    }
    let len = u32::from_le_bytes(header[6..10].try_into().unwrap()) as usize;
    let kind = u32::from_le_bytes(header[10..14].try_into().unwrap());
    if !match response {
        Some(expected) => kind == expected,
        None => kind & IPC_EVENT_MASK != 0,
    } {
        return Err("unexpected Sway IPC frame type".into());
    }
    if len > 16 * 1024 * 1024 {
        return Err("Sway IPC frame is too large".into());
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    Ok(body)
}

fn ipc_request(stream: &mut UnixStream, kind: u32, payload: &[u8]) -> AppResult<Value> {
    let mut frame = Vec::with_capacity(14 + payload.len());
    frame.extend_from_slice(b"i3-ipc");
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(&kind.to_le_bytes());
    frame.extend_from_slice(payload);
    stream.write_all(&frame)?;
    Ok(serde_json::from_slice(&read_frame(stream, Some(kind))?)?)
}

fn select_output<'a>(outputs: &'a Value, target: Option<&str>) -> Option<&'a str> {
    let active = outputs
        .as_array()?
        .iter()
        .filter(|output| output["active"] == true);
    active
        .filter(|output| target.is_none_or(|name| output["name"] == name))
        .max_by_key(|output| output["focused"] == true)?["name"]
        .as_str()
}

fn rect(node: &Value) -> Option<Rect> {
    let r = &node["rect"];
    Some(Rect::new(
        r["x"].as_f64()?,
        r["y"].as_f64()?,
        r["width"].as_f64()?,
        r["height"].as_f64()?,
    ))
}

fn foreground(tree: &Value, target: &str, bounds: Rect) -> (DesktopEvent, bool) {
    fn focused<'a>(
        node: &'a Value,
        target: &str,
        on_target: bool,
        fullscreen: bool,
    ) -> Option<(&'a Value, bool)> {
        if node["visible"] == false {
            return None;
        }
        let kind = node["type"].as_str()?;
        let on_target = if kind == "output" {
            node["name"] == target
        } else {
            on_target
        };
        let window = matches!(kind, "con" | "floating_con");
        let fullscreen = fullscreen
            || (window
                && match node["fullscreen_mode"].as_u64() {
                    Some(1) => on_target,
                    Some(2) => true,
                    _ => false,
                });
        if window && node["focused"] == true {
            return Some((node, fullscreen));
        }
        ["nodes", "floating_nodes"]
            .into_iter()
            .flat_map(|key| node[key].as_array().into_iter().flatten())
            .find_map(|child| focused(child, target, on_target, fullscreen))
    }
    let Some((node, fullscreen)) = focused(tree, target, true, false) else {
        return (DesktopEvent::idle(), false);
    };
    let app_id = node["app_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .or_else(|| node["window_properties"]["class"].as_str());
    if node["pid"].as_u64() == Some(std::process::id().into()) || app_id == Some("liver") {
        return (DesktopEvent::idle(), false);
    }
    let event = DesktopEvent::Foreground {
        covers_target: fullscreen || rect(node).is_some_and(|r| r.covers(bounds)),
        app_id: app_id.map(str::to_owned),
    };
    (event, !fullscreen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MONITOR: &str = "DP-2";
    const TARGET: Rect = Rect::new(-1280., 0., 1280., 720.);

    #[test]
    fn title_events_do_not_rescan_the_tree_while_a_game_is_paused() {
        assert!(!needs_snapshot(
            br#"{"change":"title","container":{"id":123}}"#
        ));
        assert!(needs_snapshot(br#"{"change":"focus"}"#));
        assert!(needs_snapshot(br#"{"change":"fullscreen_mode"}"#));
        assert!(needs_snapshot(br#"{"change":"unspecified"}"#));
    }

    fn event(view: Value) -> DesktopEvent {
        let tree = json!({"type":"root","nodes":[{"type":"output","name":MONITOR,"nodes":[
            {"type":"workspace","fullscreen_mode":1,"floating_nodes":[view]}
        ]}]});
        foreground(&tree, MONITOR, TARGET).0
    }

    #[test]
    fn floating_view_inherits_container_fullscreen_but_not_workspace() {
        let view = json!({"type":"floating_con","focused":true,"visible":true,
            "window_properties":{"class":"XGame"},"rect":{"x":-1280,"y":26,"width":1280,"height":694}});
        assert_eq!(
            event(view.clone()),
            DesktopEvent::Foreground {
                covers_target: false,
                app_id: Some("XGame".into())
            }
        );
        for mode in [1, 2] {
            let parent = json!({"type":"con","fullscreen_mode":mode,"nodes":[view]});
            assert_eq!(
                event(parent),
                DesktopEvent::Foreground {
                    covers_target: true,
                    app_id: Some("XGame".into())
                }
            );
        }
    }

    #[test]
    fn only_visible_focused_views_on_the_target_count_as_fullscreen() {
        let mut node = json!({"type":"con","focused":true,"visible":true,
            "rect":{"x":-1280,"y":0,"width":1280,"height":720}});
        assert_eq!(
            event(node.clone()),
            DesktopEvent::Foreground {
                covers_target: true,
                app_id: None
            }
        );
        node["visible"] = json!(false);
        assert_eq!(event(node.clone()), DesktopEvent::idle());
        node["visible"] = json!(true);
        node["focused"] = json!(false);
        assert_eq!(event(node.clone()), DesktopEvent::idle());
        node["focused"] = json!(true);
        node["pid"] = json!(std::process::id());
        assert_eq!(event(node), DesktopEvent::idle());
        let other = json!({"type":"output","name":"HDMI-A-1","nodes":[{
            "type":"con","focused":true,"visible":true,"fullscreen_mode":1,"app_id":"movie",
            "rect":{"x":0,"y":0,"width":1280,"height":720}
        }]});
        assert_eq!(
            foreground(&other, MONITOR, TARGET).0,
            DesktopEvent::Foreground {
                covers_target: false,
                app_id: Some("movie".into())
            }
        );
    }

    #[test]
    fn only_a_focused_window_without_fullscreen_events_needs_geometry_checks() {
        let view = json!({"type":"floating_con", "visible":true, "focused":true,"app_id":"a"});
        assert!(foreground(&view, MONITOR, TARGET).1);
        let full = json!({"type":"con", "fullscreen_mode":1, "nodes":[view]});
        assert!(!foreground(&full, MONITOR, TARGET).1);
        assert!(
            !foreground(
                &json!({"type":"workspace", "focused":true}),
                MONITOR,
                TARGET
            )
            .1
        );
    }

    #[test]
    fn selects_focused_active_output_and_never_substitutes_for_a_lost_target() {
        let outputs = json!([
            {"name":"DP-1","active":true,"focused":false},
            {"name":"DP-2","active":true,"focused":true},
            {"name":"DP-3","active":false}
        ]);
        assert_eq!(select_output(&outputs, None), Some(MONITOR));
        assert_eq!(select_output(&outputs, Some("DP-1")), Some("DP-1"));
        assert_eq!(select_output(&outputs, Some("DP-3")), None);
        assert_eq!(select_output(&outputs, Some("missing")), None);
    }

    #[test]
    fn ipc_framing_rejects_events_and_unbounded_lengths() {
        for (len, kind) in [(0, IPC_EVENT_MASK | IPC_GET_TREE), (u32::MAX, IPC_GET_TREE)] {
            let (mut client, mut peer) = UnixStream::pair().unwrap();
            let responder = thread::spawn(move || {
                let mut header = [0u8; 14];
                peer.read_exact(&mut header).unwrap();
                assert_eq!(header, *b"i3-ipc\0\0\0\0\x04\0\0\0");
                header[6..10].copy_from_slice(&len.to_le_bytes());
                header[10..14].copy_from_slice(&kind.to_le_bytes());
                peer.write_all(&header).unwrap();
            });
            assert!(ipc_request(&mut client, IPC_GET_TREE, &[]).is_err());
            responder.join().unwrap();
        }
    }
}
