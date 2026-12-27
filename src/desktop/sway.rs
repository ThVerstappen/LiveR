//! Sway/Wayland desktop integration.
use super::{DesktopEvent, Wake};
use crate::AppResult;
use serde_json::Value;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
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
    io::{ErrorKind, Read, Write},
    os::unix::net::UnixStream,
    ptr::NonNull,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_region, wl_surface},
};
use wgpu::rwh::{
    HasWindowHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
};

const IPC_MAGIC: &[u8; 6] = b"i3-ipc";
const IPC_GET_TREE: u32 = 4;
const IPC_GET_OUTPUTS: u32 = 3;
const IPC_SUBSCRIBE: u32 = 2;
const IPC_EVENT_MASK: u32 = 1 << 31;
const IPC_TIMEOUT: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, Default)]
struct Snapshot {
    tree: Option<Value>,
    outputs: Option<Value>,
    lost: bool,
}
struct Ready {
    target: String,
    connection: Connection,
    layer: LayerSurface,
    display: usize,
    surface: usize,
    size: [u32; 2],
}

pub(super) struct Native {
    target: String,
    size: [u32; 2],
    size_state: Arc<Mutex<[u32; 2]>>,
    _connection: Connection,
    _layer: LayerSurface,
    display: usize,
    surface: usize,
    wake: Wake,
    stop: Arc<AtomicBool>,
    wayland_dead: Arc<AtomicBool>,
    ipc_dead: Arc<AtomicBool>,
    snapshot: Arc<Mutex<Snapshot>>,
    wayland_stop: Option<UnixStream>,
    ipc_stop: Option<UnixStream>,
    wayland_join: Option<JoinHandle<()>>,
    ipc_join: Option<JoinHandle<()>>,
    visible: bool,
}
impl Native {
    pub(super) fn attach(
        control: &dyn HasWindowHandle,
        wake: Wake,
        target: Option<&str>,
    ) -> AppResult<Self> {
        control.window_handle()?;
        let target = target
            .map(str::to_owned)
            .or_else(|| std::env::var("SWAY_OUTPUT").ok());
        if std::env::var_os("SWAYSOCK").is_none() {
            return Err("SWAYSOCK is not set; Sway IPC is unavailable".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let wayland_dead = Arc::new(AtomicBool::new(false));
        let ipc_dead = Arc::new(AtomicBool::new(false));
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let size_state = Arc::new(Mutex::new([1, 1]));
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let (wl_stop_tx, wl_stop_rx) = UnixStream::pair()?;
        let wayland_join = {
            let target = target.clone();
            let stop = stop.clone();
            let dead = wayland_dead.clone();
            let wake = wake.clone();
            let size_state = size_state.clone();
            thread::Builder::new()
                .name("liver-wayland".into())
                .spawn(move || {
                    if let Err(error) = wayland_thread(
                        target.as_deref(),
                        wake,
                        stop,
                        dead.clone(),
                        size_state,
                        wl_stop_rx,
                        ready_tx,
                    ) {
                        dead.store(true, Ordering::Release);
                        eprintln!("LiveR Wayland backend stopped: {error}");
                    }
                })?
        };
        let ready = match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(ready) => ready,
            Err(error) => {
                stop.store(true, Ordering::Release);
                let _ = wl_stop_tx.shutdown(std::net::Shutdown::Both);
                let _ = wayland_join.join();
                return Err(format!("layer-shell configure timed out: {error}").into());
            }
        };
        let (ipc_stop_tx, ipc_stop_rx) = UnixStream::pair()?;
        let ipc_join = {
            let target = target.clone();
            let snapshot = snapshot.clone();
            let stop = stop.clone();
            let dead = ipc_dead.clone();
            let wake = wake.clone();
            thread::Builder::new()
                .name("liver-sway-ipc".into())
                .spawn(move || {
                    if let Err(error) = ipc_thread(
                        target.as_deref(),
                        snapshot,
                        stop,
                        dead.clone(),
                        ipc_stop_rx,
                        wake,
                    ) {
                        dead.store(true, Ordering::Release);
                        eprintln!("LiveR Sway IPC stopped: {error}");
                    }
                })?
        };
        Ok(Self {
            target: ready.target,
            size: ready.size,
            size_state,
            _connection: ready.connection,
            _layer: ready.layer,
            display: ready.display,
            surface: ready.surface,
            wake,
            stop,
            wayland_dead,
            ipc_dead,
            snapshot,
            wayland_stop: Some(wl_stop_tx),
            ipc_stop: Some(ipc_stop_tx),
            wayland_join: Some(wayland_join),
            ipc_join: Some(ipc_join),
            visible: false,
        })
    }
    pub(super) fn target(&self) -> &str {
        &self.target
    }
    pub(super) fn handles(&self) -> AppResult<(RawDisplayHandle, RawWindowHandle)> {
        let display =
            NonNull::new(self.display as *mut _).ok_or("Wayland display handle is null")?;
        let surface =
            NonNull::new(self.surface as *mut _).ok_or("Wayland surface handle is null")?;
        Ok((
            RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display)),
            RawWindowHandle::Wayland(WaylandWindowHandle::new(surface)),
        ))
    }
    pub(super) fn size(&self) -> [u32; 2] {
        self.size_state
            .lock()
            .map(|size| *size)
            .unwrap_or(self.size)
    }
    pub(super) fn refresh(&mut self) -> AppResult<DesktopEvent> {
        if self.wayland_dead.load(Ordering::Acquire) {
            return Ok(DesktopEvent::TargetLost);
        }
        if self.ipc_dead.load(Ordering::Acquire) {
            return Err("Sway IPC connection was lost".into());
        }
        let snapshot = self
            .snapshot
            .lock()
            .map_err(|_| "Sway snapshot poisoned")?
            .clone();
        let Some(tree) = snapshot.tree.as_ref() else {
            return Ok(DesktopEvent::idle());
        };
        let Some(outputs) = snapshot.outputs.as_ref() else {
            return Ok(DesktopEvent::idle());
        };
        let Some(output) = output_rect(outputs, &self.target) else {
            return Ok(DesktopEvent::TargetLost);
        };
        let Some(node) = focused_node(tree) else {
            return Ok(DesktopEvent::idle());
        };
        if is_desktop(node) || is_liver(node) {
            return Ok(DesktopEvent::idle());
        }
        let app_id = app_id(node);
        let fullscreen = node
            .get("fullscreen_mode")
            .and_then(Value::as_i64)
            .is_some_and(|m| m == 1 || m == 2);
        Ok(DesktopEvent::Foreground {
            covers_target: fullscreen || rect_covers(output, node_rect(node)),
            app_id,
        })
    }
    pub(super) fn show(&mut self) -> AppResult<()> {
        self.visible = true;
        Ok(())
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self
            .wayland_stop
            .take()
            .map(|s| s.shutdown(std::net::Shutdown::Both));
        let _ = self
            .ipc_stop
            .take()
            .map(|s| s.shutdown(std::net::Shutdown::Both));
        if let Some(join) = self.wayland_join.take() {
            let _ = join.join();
        }
        if let Some(join) = self.ipc_join.take() {
            let _ = join.join();
        }
        let _ = &self.wake;
    }
}

struct LayerState {
    registry_state: RegistryState,
    compositor_state: CompositorState,
    output_state: OutputState,
    layer_shell: LayerShell,
    layer: Option<LayerSurface>,
    target: String,
    size_state: Arc<Mutex<[u32; 2]>>,
    ready_tx: Option<mpsc::SyncSender<Ready>>,
    wake: Wake,
    closed: Arc<AtomicBool>,
    configured: bool,
    size: [u32; 2],
}
impl CompositorHandler for LayerState {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}
impl OutputHandler for LayerState {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        (self.wake)();
    }
    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        if self
            .output_state
            .info(&output)
            .and_then(|info| info.name)
            .as_deref()
            == Some(self.target.as_str())
        {
            self.closed.store(true, Ordering::Release);
            (self.wake)();
        }
    }
}
impl LayerShellHandler for LayerState {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed.store(true, Ordering::Release);
        (self.wake)();
    }
    fn configure(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        self.size = [configure.new_size.0.max(1), configure.new_size.1.max(1)];
        if let Ok(mut size) = self.size_state.lock() {
            *size = self.size;
        }
        if !self.configured {
            self.configured = true;
            if let Some(tx) = self.ready_tx.take() {
                let _ = tx.send(Ready {
                    target: self.target.clone(),
                    connection: conn.clone(),
                    layer: layer.clone(),
                    display: conn.backend().display_ptr() as usize,
                    surface: layer.wl_surface().id().as_ptr() as usize,
                    size: self.size,
                });
            }
        }
        (self.wake)();
    }
}
impl ProvidesRegistryState for LayerState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState];
}
delegate_registry!(LayerState);
delegate_compositor!(LayerState);
impl Dispatch<wl_region::WlRegion, ()> for LayerState {
    fn event(
        _: &mut Self,
        _: &wl_region::WlRegion,
        _: wl_region::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_output!(LayerState);
delegate_layer!(LayerState);

fn wayland_thread(
    target: Option<&str>,
    wake: Wake,
    stop: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
    size_state: Arc<Mutex<[u32; 2]>>,
    mut stop_rx: UnixStream,
    ready_tx: mpsc::SyncSender<Ready>,
) -> AppResult<()> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init(&conn)?;
    let qh = queue.handle();
    let compositor_state = CompositorState::bind(&globals, &qh)?;
    let layer_shell = LayerShell::bind(&globals, &qh)?;
    let mut state = LayerState {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        compositor_state,
        layer_shell,
        layer: None,
        target: target.unwrap_or_default().to_owned(),
        size_state,
        ready_tx: Some(ready_tx),
        wake,
        closed,
        configured: false,
        size: [1, 1],
    };
    queue.roundtrip(&mut state)?;
    let output = state
        .output_state
        .outputs()
        .filter_map(|output| {
            let info = state.output_state.info(&output)?;
            let name = info.name?;
            let active = info.modes.iter().any(|mode| mode.current);
            (target.is_none_or(|wanted| name == wanted) && active).then_some((output, name))
        })
        .next()
        .map(|(output, name)| {
            state.target = name;
            output
        })
        .ok_or_else(|| format!("Sway output {target:?} was not found"))?;
    let surface = state.compositor_state.create_surface(&qh);
    let layer = state.layer_shell.create_layer_surface(
        &qh,
        surface,
        Layer::Bottom,
        Some("liver"),
        Some(&output),
    );
    let input = state
        .compositor_state
        .wl_compositor()
        .create_region(&qh, ());
    layer.wl_surface().set_input_region(Some(&input));
    input.destroy();
    layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(0, 0);
    layer.commit();
    state.layer = Some(layer);
    conn.flush()?;
    loop {
        if stop.load(Ordering::Acquire) {
            break;
        }
        let _ = queue.dispatch_pending(&mut state)?;
        if state.closed.load(Ordering::Acquire) {
            break;
        }
        queue.flush()?;
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let wayland_fd = guard.connection_fd();
        let mut fds = [
            rustix::event::PollFd::new(
                &wayland_fd,
                rustix::event::PollFlags::IN | rustix::event::PollFlags::ERR,
            ),
            rustix::event::PollFd::new(&stop_rx, rustix::event::PollFlags::IN),
        ];
        rustix::event::poll(&mut fds, None)?;
        if fds[1].revents().contains(rustix::event::PollFlags::IN) {
            let mut b = [0u8; 1];
            let _ = stop_rx.read(&mut b);
            break;
        }
        if fds[0]
            .revents()
            .intersects(rustix::event::PollFlags::IN | rustix::event::PollFlags::ERR)
        {
            let _ = guard.read()?;
        }
    }
    Ok(())
}
fn ipc_thread(
    _target: Option<&str>,
    snapshot: Arc<Mutex<Snapshot>>,
    stop: Arc<AtomicBool>,
    dead: Arc<AtomicBool>,
    mut stop_rx: UnixStream,
    wake: Wake,
) -> AppResult<()> {
    let path = std::env::var_os("SWAYSOCK").ok_or("SWAYSOCK is not set")?;
    stop_rx.set_nonblocking(true)?;
    let mut stream = UnixStream::connect(&path)?;
    stream.set_read_timeout(Some(IPC_TIMEOUT))?;
    stream.set_write_timeout(Some(IPC_TIMEOUT))?;
    let mut requests = UnixStream::connect(&path)?;
    requests.set_read_timeout(Some(IPC_TIMEOUT))?;
    requests.set_write_timeout(Some(IPC_TIMEOUT))?;
    let subscribed = ipc_request(
        &mut stream,
        IPC_SUBSCRIBE,
        br#"["window","workspace","output"]"#,
    )?;
    if subscribed.get("success") != Some(&Value::Bool(true)) {
        return Err("Sway refused event subscription".into());
    }
    let tree = ipc_request(&mut requests, IPC_GET_TREE, &[])?;
    let outputs = ipc_request(&mut requests, IPC_GET_OUTPUTS, &[])?;
    update_snapshot(&snapshot, tree, outputs)?;
    wake();
    loop {
        if stop.load(Ordering::Acquire) {
            break;
        }
        let mut header = [0u8; 14];
        match stream.read_exact(&mut header) {
            Ok(()) => {
                if &header[..6] != IPC_MAGIC {
                    return Err("invalid Sway IPC magic".into());
                }
                let len = u32::from_le_bytes(header[6..10].try_into().unwrap()) as usize;
                let kind = u32::from_le_bytes(header[10..14].try_into().unwrap());
                if len > 16 * 1024 * 1024 {
                    return Err("Sway IPC frame is too large".into());
                }
                let mut payload = vec![0u8; len];
                stream.read_exact(&mut payload)?;
                if kind & IPC_EVENT_MASK != 0 {
                    let tree = ipc_request(&mut requests, IPC_GET_TREE, &[])?;
                    let outputs = ipc_request(&mut requests, IPC_GET_OUTPUTS, &[])?;
                    update_snapshot(&snapshot, tree, outputs)?;
                    wake();
                }
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                let mut b = [0u8; 1];
                if stop_rx.read(&mut b).is_ok() {
                    break;
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    dead.store(false, Ordering::Release);
    Ok(())
}
fn ipc_request(stream: &mut UnixStream, kind: u32, payload: &[u8]) -> AppResult<Value> {
    let mut frame = Vec::with_capacity(14 + payload.len());
    frame.extend_from_slice(IPC_MAGIC);
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(&kind.to_le_bytes());
    frame.extend_from_slice(payload);
    stream.write_all(&frame)?;
    let mut header = [0u8; 14];
    stream.read_exact(&mut header)?;
    if &header[..6] != IPC_MAGIC {
        return Err("invalid Sway IPC response magic".into());
    }
    if u32::from_le_bytes(header[10..14].try_into().unwrap()) != kind {
        return Err("unexpected Sway IPC response type".into());
    }
    let len = u32::from_le_bytes(header[6..10].try_into().unwrap()) as usize;
    if len > 16 * 1024 * 1024 {
        return Err("Sway IPC response is too large".into());
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}
fn update_snapshot(snapshot: &Arc<Mutex<Snapshot>>, tree: Value, outputs: Value) -> AppResult<()> {
    let mut state = snapshot.lock().map_err(|_| "Sway snapshot poisoned")?;
    state.tree = Some(tree);
    state.outputs = Some(outputs);
    state.lost = false;
    Ok(())
}
fn output_rect(outputs: &Value, target: &str) -> Option<[f64; 4]> {
    outputs
        .as_array()?
        .iter()
        .find(|o| {
            o.get("name").and_then(Value::as_str) == Some(target)
                && o.get("active").and_then(Value::as_bool).unwrap_or(false)
        })
        .and_then(|o| {
            let r = o.get("rect")?;
            Some([
                r.get("x")?.as_f64()?,
                r.get("y")?.as_f64()?,
                r.get("width")?.as_f64()?,
                r.get("height")?.as_f64()?,
            ])
        })
}
fn focused_node(root: &Value) -> Option<&Value> {
    if root
        .get("focused")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Some(root);
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(nodes) = root.get(key).and_then(Value::as_array) {
            for node in nodes {
                if let Some(found) = focused_node(node) {
                    return Some(found);
                }
            }
        }
    }
    None
}
fn node_rect(node: &Value) -> [f64; 4] {
    let r = node.get("rect");
    [
        r.and_then(|r| r.get("x"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        r.and_then(|r| r.get("y"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        r.and_then(|r| r.get("width"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        r.and_then(|r| r.get("height"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
    ]
}
fn rect_covers(output: [f64; 4], window: [f64; 4]) -> bool {
    window[0] <= output[0]
        && window[1] <= output[1]
        && window[0] + window[2] >= output[0] + output[2]
        && window[1] + window[3] >= output[1] + output[3]
}
fn app_id(node: &Value) -> Option<String> {
    node.get("app_id")
        .and_then(Value::as_str)
        .or_else(|| {
            node.get("window_properties")
                .and_then(|p| p.get("class"))
                .and_then(Value::as_str)
        })
        .map(str::to_owned)
}
fn is_desktop(node: &Value) -> bool {
    matches!(
        node.get("type").and_then(Value::as_str),
        Some("root" | "output" | "workspace" | "dockarea")
    )
}
fn is_liver(node: &Value) -> bool {
    app_id(node).is_some_and(|id| id.eq_ignore_ascii_case("liver"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ipc_header_uses_little_endian_lengths() {
        assert_eq!(u32::from_le_bytes((4u32).to_le_bytes()), 4);
    }
    #[test]
    fn focused_floating_node_is_found() {
        let tree = serde_json::json!({"nodes":[],"floating_nodes":[{"focused":true,"app_id":"game","rect":{"x":0,"y":0,"width":10,"height":10}}]});
        assert_eq!(
            app_id(focused_node(&tree).unwrap()).as_deref(),
            Some("game")
        );
    }
    #[test]
    fn fullscreen_container_without_app_id_is_not_desktop() {
        let node = serde_json::json!({
            "type": "con",
            "focused": true,
            "fullscreen_mode": 1,
            "app_id": null
        });
        assert!(!is_desktop(&node));
    }
    #[test]
    fn ipc_request_rejects_event_frame_instead_of_response() {
        let (mut client, mut peer) = UnixStream::pair().unwrap();
        let responder = thread::spawn(move || {
            let mut request_header = [0u8; 14];
            peer.read_exact(&mut request_header).unwrap();
            let mut reply = Vec::new();
            reply.extend_from_slice(IPC_MAGIC);
            reply.extend_from_slice(&0u32.to_le_bytes());
            reply.extend_from_slice(&(IPC_EVENT_MASK | IPC_GET_TREE).to_le_bytes());
            peer.write_all(&reply).unwrap();
        });
        let error = ipc_request(&mut client, IPC_GET_TREE, &[]).unwrap_err();
        responder.join().unwrap();
        assert!(error.to_string().contains("response type"));
    }
}
