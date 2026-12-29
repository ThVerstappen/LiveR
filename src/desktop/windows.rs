//! Explorer's desktop hierarchy is undocumented. Accept only the classic WorkerW behind
//! the icon host, or the Windows 11 layout with icons and WorkerW under Progman.

#![cfg(windows)]
#![allow(unsafe_op_in_unsafe_fn)]

use super::{AppResult, DesktopEvent, Rect, Wake};
use ::windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice2, IDCompositionDevice, IDCompositionTarget,
};
use ::windows::core::Interface;
use std::cell::RefCell;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use wgpu::rwh::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
    MONITORINFOEXW, PAINTSTRUCT, ScreenToClient,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

fn win_error(operation: &str) -> Box<dyn std::error::Error> {
    std::io::Error::other(format!("{operation}: {}", std::io::Error::last_os_error())).into()
}

struct Listener {
    wake: Wake,
    shell_changed: bool,
    foreground: HWND,
    announced: Option<(HWND, Instant)>,
    watched: [HWND; 5],
    closing: bool,
}

// Out-of-context WinEvents and both subclasses run on the installing UI thread.
thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

// TaskbarCreated may arrive long after the last bounded attachment attempt.
pub(super) struct ShellWatch(HWND);

impl ShellWatch {
    pub(super) fn new(control: &dyn HasWindowHandle, wake: Wake) -> AppResult<Self> {
        let RawWindowHandle::Win32(handle) = control.window_handle()?.as_raw() else {
            return Err("Windows desktop integration needs a Win32 window handle".into());
        };
        unsafe { Self::install(handle.hwnd.get() as HWND, wake) }
    }

    unsafe fn install(control: HWND, wake: Wake) -> AppResult<Self> {
        if GetWindowThreadProcessId(control, null_mut()) != GetCurrentThreadId()
            || GetAncestor(control, GA_ROOT) != control
            || LISTENER.with_borrow(Option::is_some)
        {
            return Err("expected one top-level control window on this UI thread".into());
        }
        let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
        if taskbar == 0 || SetWindowSubclass(control, Some(window_proc), 1, taskbar as usize) == 0 {
            return Err(win_error("register control shell notifications"));
        }
        LISTENER.replace(Some(Listener {
            wake,
            shell_changed: false,
            foreground: null_mut(),
            announced: None,
            watched: [null_mut(); 5],
            closing: false,
        }));
        Ok(Self(control))
    }

    pub(super) fn take_change(&self) -> bool {
        LISTENER.with_borrow_mut(|slot| {
            slot.as_mut()
                .is_some_and(|s| std::mem::take(&mut s.shell_changed))
        })
    }
}

impl Drop for ShellWatch {
    fn drop(&mut self) {
        LISTENER.take();
        unsafe { RemoveWindowSubclass(self.0, Some(window_proc), 1) };
    }
}

fn relevant_event(
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    foreground: HWND,
    watched: &[HWND],
) -> bool {
    event == EVENT_SYSTEM_FOREGROUND
        || (!hwnd.is_null()
            && object == OBJID_WINDOW
            && child == CHILDID_SELF as i32
            && (hwnd == foreground || watched.contains(&hwnd)))
}

fn notify(filter: impl FnOnce(&Listener) -> bool) {
    let wake = LISTENER.with_borrow(|slot| {
        slot.as_ref()
            .filter(|listener| filter(listener))
            .map(|listener| listener.wake.clone())
    });
    if let Some(wake) = wake {
        wake();
    }
}

unsafe extern "system" fn win_event_callback(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND {
        // SDL can announce its window before GetForegroundWindow stops returning Progman.
        LISTENER.with_borrow_mut(|slot| {
            if let Some(listener) = slot {
                listener.announced = Some((hwnd, Instant::now() + Duration::from_millis(200)));
            }
        });
    }
    notify(|listener| {
        relevant_event(
            event,
            hwnd,
            object,
            child,
            listener
                .announced
                .map_or(listener.foreground, |(window, _)| window),
            &listener.watched,
        )
    });
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    taskbar_created: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(window_proc), id);
        notify(|_| true);
    } else if message == WM_DISPLAYCHANGE
        || message == WM_DPICHANGED
        || message == WM_DPICHANGED_AFTERPARENT
        || (taskbar_created != 0 && message as usize == taskbar_created)
    {
        if taskbar_created != 0 {
            LISTENER.with_borrow_mut(|slot| {
                if let Some(listener) = slot {
                    listener.shell_changed = true;
                }
            });
        }
        notify(|_| true);
    } else if taskbar_created == 0 {
        match message {
            WM_CLOSE => {
                // Defer child destruction until the event loop has released the swap chain.
                LISTENER.with_borrow_mut(|slot| {
                    if let Some(listener) = slot {
                        listener.closing = true;
                    }
                });
                notify(|_| true);
                return 0;
            }
            WM_NCHITTEST => return HTTRANSPARENT as LRESULT,
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                // Consume pending paints on a hidden child so the event loop can present its first frame.
                let mut paint = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut paint);
                EndPaint(hwnd, &paint);
                return 0;
            }
            _ => {}
        }
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

unsafe fn pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    pid
}

unsafe fn class_name(hwnd: HWND) -> String {
    let mut name = [0u16; 64];
    let length = GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32);
    String::from_utf16_lossy(&name[..length as usize])
}

struct ShellLayer {
    root: HWND,
    host: HWND,
    icons: HWND,
    worker: HWND,
    explorer: u32,
}

impl ShellLayer {
    unsafe fn locate(target: Rect) -> AppResult<Self> {
        let root = GetShellWindow();
        let explorer = pid(root);
        if explorer == 0 || class_name(root) != "Progman" {
            return Err("Explorer desktop is unavailable".into());
        }
        for attempt in 0..2 {
            let mut host = root;
            loop {
                if pid(host) == explorer {
                    let icons = FindWindowExW(host, null_mut(), w!("SHELLDLL_DefView"), null());
                    if !icons.is_null() {
                        let mut worker = FindWindowExW(host, icons, w!("WorkerW"), null());
                        if host != root || worker.is_null() {
                            worker = FindWindowExW(null_mut(), host, w!("WorkerW"), null());
                        }
                        let layer = Self {
                            root,
                            host,
                            icons,
                            worker,
                            explorer,
                        };
                        if layer.valid(target) {
                            return Ok(layer);
                        }
                    }
                }
                host = FindWindowExW(
                    null_mut(),
                    if host == root { null_mut() } else { host },
                    w!("WorkerW"),
                    null(),
                );
                if host.is_null() {
                    break;
                }
            }
            if attempt == 0 {
                const WM_SPAWN_WORKER: u32 = 0x052c;
                SendMessageTimeoutW(
                    root,
                    WM_SPAWN_WORKER,
                    0xd,
                    1,
                    SMTO_ABORTIFHUNG,
                    250,
                    null_mut(),
                );
            }
        }
        Err("cannot validate Explorer desktop layers".into())
    }

    unsafe fn nested(&self) -> bool {
        GetAncestor(self.worker, GA_PARENT) == self.root
    }

    unsafe fn parent(&self) -> HWND {
        if self.nested() {
            self.root
        } else {
            self.worker
        }
    }

    unsafe fn valid(&self, target: Rect) -> bool {
        GetShellWindow() == self.root
            && [self.root, self.host, self.icons, self.worker]
                .into_iter()
                .all(|hwnd| pid(hwnd) == self.explorer)
            && GetParent(self.icons) == self.host
            && class_name(self.icons) == "SHELLDLL_DefView"
            && class_name(self.worker) == "WorkerW"
            && if self.nested() {
                self.host == self.root
                    && FindWindowExW(self.root, self.icons, w!("WorkerW"), null()) == self.worker
            } else {
                // A freshly restarted Explorer can expose small hidden WorkerW helper windows first.
                IsWindowVisible(self.worker) != 0
                    && window_frame(self.worker).is_some_and(|frame| frame.covers(target))
                    && GetAncestor(self.worker, GA_ROOT) == self.worker
                    && FindWindowExW(null_mut(), self.host, w!("WorkerW"), null()) == self.worker
            }
    }
}

fn rect(value: RECT) -> Rect {
    Rect::new(
        value.left as f64,
        value.top as f64,
        (value.right - value.left) as f64,
        (value.bottom - value.top) as f64,
    )
}

fn monitor_matches(target: Option<&str>, device: &str, primary: bool) -> bool {
    target.map_or(primary, |name| name.eq_ignore_ascii_case(device))
}

fn wallpaper_dpi_matches(child: u32, host: u32, monitor: u32) -> bool {
    // Progman can retain its original DPI after a scale change. Check physical bounds separately.
    child != 0 && (child == host || child == monitor)
}

struct Monitor {
    handle: HMONITOR,
    name: String,
    frame: Rect,
    dpi: u32,
}

impl Monitor {
    unsafe fn read(handle: HMONITOR, target: Option<&str>) -> Option<Self> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(handle, &mut info.monitorInfo) == 0 {
            return None;
        }
        let end = info.szDevice.iter().position(|&c| c == 0)?;
        let name = String::from_utf16_lossy(&info.szDevice[..end]);
        let primary = info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0;
        let (mut dpi, mut y) = (0, 0);
        if name.is_empty()
            || !monitor_matches(target, &name, primary)
            || GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut y) < 0
            || dpi == 0
            || dpi != y
        {
            return None;
        }
        Some(Self {
            handle,
            name,
            frame: rect(info.monitorInfo.rcMonitor),
            dpi,
        })
    }

    unsafe fn select(target: Option<&str>) -> AppResult<Self> {
        unsafe extern "system" fn collect(
            handle: HMONITOR,
            _: HDC,
            _: *mut RECT,
            data: LPARAM,
        ) -> i32 {
            (*(data as *mut Vec<HMONITOR>)).push(handle);
            1
        }
        let mut monitors = Vec::<HMONITOR>::new();
        if EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            (&mut monitors as *mut _) as LPARAM,
        ) == 0
        {
            return Err(win_error("EnumDisplayMonitors"));
        }
        monitors
            .into_iter()
            .find_map(|handle| Self::read(handle, target))
            .ok_or_else(|| "target monitor or DPI is unavailable".into())
    }
}

unsafe fn window_frame(hwnd: HWND) -> Option<Rect> {
    let mut frame = RECT::default();
    let status = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS as u32,
        (&mut frame as *mut RECT).cast(),
        size_of::<RECT>() as u32,
    );
    if status < 0 && GetWindowRect(hwnd, &mut frame) == 0 {
        return None;
    }
    Some(rect(frame))
}

unsafe fn process_path(pid: u32) -> Option<String> {
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if process.is_null() {
        return None;
    }
    let mut path = vec![0u16; 32768];
    let mut length = path.len() as u32;
    let found =
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut length);
    CloseHandle(process);
    (found != 0).then(|| String::from_utf16_lossy(&path[..length as usize]))
}

unsafe fn foreground_event(hwnd: HWND, target: Rect) -> DesktopEvent {
    let owner = pid(hwnd);
    if owner == 0
        || owner == std::process::id()
        || IsWindowVisible(hwnd) == 0
        || IsIconic(hwnd) != 0
        || hwnd == GetShellWindow()
        || hwnd == GetDesktopWindow()
        || matches!(
            class_name(hwnd).as_str(),
            "Progman" | "WorkerW" | "SHELLDLL_DefView" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
    {
        return DesktopEvent::idle();
    }
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        size_of::<u32>() as u32,
    ) >= 0
        && cloaked != 0
    {
        return DesktopEvent::idle();
    }
    DesktopEvent::foreground(target, window_frame(hwnd), process_path(owner))
}

struct Composition {
    _target: IDCompositionTarget,
    device: IDCompositionDevice,
}

pub(super) struct Native {
    child: HWND,
    layer: ShellLayer,
    monitor: Monitor,
    hooks: Vec<HWINEVENTHOOK>,
    composition: Option<Composition>,
    shown: bool,
    pub(super) next_check: Option<Instant>,
}

impl Native {
    pub(super) fn attach(target: Option<&str>) -> AppResult<Self> {
        unsafe {
            let monitor = Monitor::select(target)?;
            let layer = ShellLayer::locate(monitor.frame)?;
            let frame = monitor.frame;
            let parent = layer.parent();
            let mut origin = POINT {
                x: frame.x as i32,
                y: frame.y as i32,
            };
            if ScreenToClient(parent, &mut origin) == 0 {
                return Err(win_error("ScreenToClient"));
            }
            let child = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                w!("STATIC"),
                null(),
                WS_CHILD,
                origin.x,
                origin.y,
                frame.width as i32,
                frame.height as i32,
                parent,
                null_mut(),
                null_mut(),
                null(),
            );
            if child.is_null() {
                return Err(win_error("CreateWindowExW(wallpaper)"));
            }
            if SetWindowSubclass(child, Some(window_proc), 1, 0) == 0 {
                let error = win_error("SetWindowSubclass(wallpaper)");
                if GetWindowThreadProcessId(child, null_mut()) == GetCurrentThreadId()
                    && GetParent(child) == parent
                    && class_name(child).eq_ignore_ascii_case("Static")
                {
                    DestroyWindow(child);
                }
                return Err(error);
            }
            let mut native = Self {
                child,
                layer,
                monitor,
                hooks: Vec::new(),
                composition: None,
                shown: false,
                next_check: None,
            };
            let layer = &native.layer;
            LISTENER.with_borrow_mut(|slot| {
                let listener = slot
                    .as_mut()
                    .expect("shell watch installed before attachment");
                listener.watched = [layer.root, layer.host, layer.icons, layer.worker, child];
                listener.closing = false;
                listener.announced = None;
            });
            let after = if layer.nested() {
                layer.icons
            } else {
                HWND_TOP
            };
            if SetLayeredWindowAttributes(child, 0, u8::MAX, LWA_ALPHA) == 0
                || SetWindowPos(
                    child,
                    after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                ) == 0
            {
                return Err(win_error("position wallpaper"));
            }
            for (first, last) in [
                (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
                (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
                (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            ] {
                let hook = SetWinEventHook(
                    first,
                    last,
                    null_mut(),
                    Some(win_event_callback),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                if hook.is_null() {
                    return Err(win_error("SetWinEventHook"));
                }
                native.hooks.push(hook);
            }
            if !native.valid() {
                return Err("wallpaper layer, client coordinates or DPI did not validate".into());
            }
            Ok(native)
        }
    }

    pub(super) fn target(&self) -> &str {
        &self.monitor.name
    }

    unsafe fn owns_child(&self) -> bool {
        GetWindowThreadProcessId(self.child, null_mut()) == GetCurrentThreadId()
            && class_name(self.child).eq_ignore_ascii_case("Static")
            && GetParent(self.child) == self.layer.parent()
    }

    unsafe fn valid(&self) -> bool {
        let mut origin = POINT::default();
        let mut client = RECT::default();
        let monitor = &self.monitor;
        let layer = &self.layer;
        !LISTENER.with_borrow(|slot| slot.as_ref().is_none_or(|listener| listener.closing))
            && self.owns_child()
            && layer.valid(monitor.frame)
            && (!self.shown || IsWindowVisible(self.child) != 0)
            && (!layer.nested() || GetWindow(self.child, GW_HWNDPREV) == layer.icons)
            && Monitor::read(monitor.handle, Some(self.target())).is_some_and(|current| {
                current.frame == monitor.frame
                    && wallpaper_dpi_matches(
                        GetDpiForWindow(self.child),
                        GetDpiForWindow(layer.parent()),
                        current.dpi,
                    )
            })
            && GetClientRect(self.child, &mut client) != 0
            && ClientToScreen(self.child, &mut origin) != 0
            && Rect::new(
                origin.x as f64,
                origin.y as f64,
                client.right as f64,
                client.bottom as f64,
            ) == monitor.frame
    }

    pub(super) fn surface(
        &mut self,
        instance: &wgpu::Instance,
    ) -> AppResult<wgpu::Surface<'static>> {
        // Explorer can destroy its children at any time. wgpu retains a COM reference
        // to this visual, so even forced destruction cannot invalidate the GPU target.
        unsafe {
            let device: IDCompositionDevice = DCompositionCreateDevice2(None)?;
            let target =
                device.CreateTargetForHwnd(::windows::Win32::Foundation::HWND(self.child), true)?;
            let visual = device.CreateVisual()?;
            target.SetRoot(&visual)?;
            let surface = instance.create_surface_unsafe(
                wgpu::SurfaceTargetUnsafe::CompositionVisual(visual.as_raw()),
            )?;
            self.composition = Some(Composition {
                _target: target,
                device,
            });
            Ok(surface)
        }
    }

    pub(super) fn size(&self) -> [u32; 2] {
        [
            self.monitor.frame.width as u32,
            self.monitor.frame.height as u32,
        ]
    }

    pub(super) fn refresh(&mut self) -> AppResult<DesktopEvent> {
        unsafe {
            if !self.valid() {
                return Ok(DesktopEvent::TargetLost);
            }
            let foreground = GetForegroundWindow();
            LISTENER.with_borrow_mut(|slot| {
                if let Some(listener) = slot {
                    listener.foreground = foreground;
                    listener.announced = listener.announced.filter(|&(window, deadline)| {
                        foreground != window && Instant::now() < deadline
                    });
                    self.next_check = listener.announced.map(|(_, deadline)| deadline);
                }
            });
            Ok(foreground_event(foreground, self.monitor.frame))
        }
    }

    pub(super) fn show(&mut self) -> AppResult<()> {
        unsafe {
            if !self.valid() {
                return Err("wallpaper target changed before first frame".into());
            }
            self.composition
                .as_ref()
                .ok_or("missing desktop visual")?
                .device
                .Commit()?;
            if SetWindowPos(
                self.child,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE,
            ) == 0
            {
                return Err(win_error("show wallpaper"));
            }
            self.shown = true;
            if !self.valid() {
                return Err("wallpaper is hidden or incorrectly positioned".into());
            }
        }
        Ok(())
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        self.composition.take();
        unsafe {
            for hook in self.hooks.drain(..) {
                UnhookWinEvent(hook);
            }
            // An HWND can be recycled after Explorer exits. Only destroy our subclass.
            if GetWindowThreadProcessId(self.child, null_mut()) == GetCurrentThreadId()
                && RemoveWindowSubclass(self.child, Some(window_proc), 1) != 0
            {
                DestroyWindow(self.child);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_created_wakes_the_control_while_the_wallpaper_is_detached() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let counter = calls.clone();
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                w!("STATIC"),
                null(),
                WS_OVERLAPPED,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!hwnd.is_null());
            let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
            let watch = ShellWatch::install(
                hwnd,
                std::sync::Arc::new(move || {
                    counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }),
            )
            .unwrap();
            assert!(LISTENER.with_borrow(|slot| slot.as_ref().unwrap().watched[4].is_null()));
            SendMessageW(hwnd, taskbar, 0, 0);
            assert!(watch.take_change());
            assert!(!watch.take_change());
            drop(watch);
            SendMessageW(hwnd, taskbar, 0, 0);
            DestroyWindow(hwnd);
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn wallpaper_can_inherit_explorer_dpi_after_a_scale_change() {
        assert!(wallpaper_dpi_matches(120, 120, 96));
        assert!(wallpaper_dpi_matches(120, 120, 144));
        assert!(wallpaper_dpi_matches(144, 120, 144));
        assert!(!wallpaper_dpi_matches(96, 120, 144));
        assert!(!wallpaper_dpi_matches(0, 0, 144));
    }

    #[test]
    fn a_child_close_requests_detach_before_window_destruction() {
        let requested = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let wake = requested.clone();
        LISTENER.replace(Some(Listener {
            shell_changed: false,
            wake: std::sync::Arc::new(move || {
                wake.store(true, std::sync::atomic::Ordering::Relaxed)
            }),
            foreground: null_mut(),
            announced: None,
            watched: [null_mut(); 5],
            closing: false,
        }));
        assert_eq!(unsafe { window_proc(null_mut(), WM_CLOSE, 0, 0, 1, 0) }, 0);
        assert!(LISTENER.take().unwrap().closing);
        assert!(requested.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn monitor_selection_tracks_the_initial_device_after_primary_changes() {
        assert!(monitor_matches(None, "DISPLAY1", true));
        assert!(!monitor_matches(None, "DISPLAY2", false));
        assert!(monitor_matches(Some("display1"), "DISPLAY1", false));
        assert!(!monitor_matches(Some("DISPLAY1"), "DISPLAY2", true));
    }

    #[test]
    fn only_relevant_events_wake_the_renderer() {
        let foreground = 1usize as HWND;
        let parent = 2usize as HWND;
        let other = 3usize as HWND;
        let relevant = |event, hwnd, object, child| {
            relevant_event(event, hwnd, object, child, foreground, &[parent])
        };
        assert!(relevant(EVENT_SYSTEM_FOREGROUND, other, 0, 0));
        assert!(relevant(EVENT_OBJECT_LOCATIONCHANGE, foreground, 0, 0));
        assert!(!relevant(EVENT_OBJECT_LOCATIONCHANGE, foreground, -4, 0));
        assert!(!relevant(EVENT_OBJECT_LOCATIONCHANGE, foreground, 0, 1));
        assert!(!relevant(EVENT_OBJECT_LOCATIONCHANGE, other, 0, 0));
        assert!(relevant(EVENT_OBJECT_DESTROY, parent, 0, 0));
        assert!(relevant(EVENT_OBJECT_DESTROY, foreground, 0, 0));
        assert!(!relevant(EVENT_OBJECT_DESTROY, other, 0, 0));
    }

    #[test]
    fn new_game_geometry_is_not_lost_when_the_foreground_query_lags() {
        let old = 1usize as HWND;
        let game = 2usize as HWND;
        let wakeups = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let count = wakeups.clone();
        LISTENER.replace(Some(Listener {
            shell_changed: false,
            wake: std::sync::Arc::new(move || {
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }),
            foreground: old,
            announced: None,
            watched: [null_mut(); 5],
            closing: false,
        }));
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_LOCATIONCHANGE] {
            unsafe { win_event_callback(null_mut(), event, game, 0, 0, 0, 0) };
        }
        LISTENER.take();
        assert_eq!(wakeups.load(std::sync::atomic::Ordering::Relaxed), 2);
    }

    #[test]
    fn rectangle_uses_physical_coordinates() {
        assert!(
            Rect::new(-1920.0, 0.0, 1920.0, 1080.0).covers(Rect::new(-1920.0, 0.0, 1920.0, 1080.0))
        );
        assert!(
            !Rect::new(0.0, 0.0, 1920.0, 1080.0).covers(Rect::new(-1920.0, 0.0, 1920.0, 1080.0))
        );
    }
}
