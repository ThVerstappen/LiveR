//! Win32 desktop integration.
//!
//! The shell hierarchy used for the wallpaper layer is an Explorer implementation detail.  The
//! lookup below accepts both the classic top-level `WorkerW` and the Windows 11 24H2 child layout.

#![cfg(windows)]
#![allow(unsafe_op_in_unsafe_fn)]

use super::{AppResult, DesktopEvent, Rect, Wake};
use std::ffi::OsString;
use std::mem::size_of;
use std::num::NonZeroIsize;
use std::os::windows::ffi::OsStringExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};
use wgpu::rwh::{
    HasWindowHandle, RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MONITORINFOEXW, MapWindowPoints,
    MonitorFromWindow,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_SPAWN_WORKER: u32 = 0x052c;
const EVENT_OBJECT_LOCATIONCHANGE: u32 = 0x800b;
const EVENT_OBJECT_DESTROY: u32 = 0x8001;

static WAKE: OnceLock<Mutex<Option<Wake>>> = OnceLock::new();

fn wake_slot() -> &'static Mutex<Option<Wake>> {
    WAKE.get_or_init(|| Mutex::new(None))
}

fn win_error(operation: &str) -> Box<dyn std::error::Error> {
    std::io::Error::other(format!("{operation}: {}", std::io::Error::last_os_error())).into()
}

unsafe extern "system" fn win_event_callback(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if let Ok(wake) = wake_slot().lock()
        && let Some(wake) = wake.as_ref()
    {
        wake();
    }
}

struct ShellLayer {
    parent: HWND,
    insert_after: HWND,
}

unsafe fn shell_layer() -> AppResult<ShellLayer> {
    let progman = FindWindowW(wide("Progman").as_ptr(), null());
    if progman.is_null() {
        return Err(win_error("FindWindowW(Progman)"));
    }
    let mut result = 0usize;
    SendMessageTimeoutW(
        progman,
        WM_SPAWN_WORKER,
        0,
        0,
        SMTO_NORMAL,
        250,
        &mut result,
    );

    let shell_class = wide("SHELLDLL_DefView");
    let worker_class = wide("WorkerW");
    let shell = FindWindowExW(progman, null_mut(), shell_class.as_ptr(), null());
    let worker = FindWindowExW(progman, null_mut(), worker_class.as_ptr(), null());
    if !shell.is_null() && !worker.is_null() {
        return Ok(ShellLayer {
            // On 24H2 both windows are children of Progman.  In that layout inserting directly
            // below the icon view avoids placing a swap chain behind the compositor's wallpaper.
            parent: progman,
            insert_after: shell,
        });
    }

    let mut search = SearchWindows {
        shell: null_mut(),
        worker: null_mut(),
    };
    EnumWindows(Some(find_shell_worker), &mut search as *mut _ as LPARAM);
    if search.shell.is_null() || search.worker.is_null() {
        return Err(win_error("locate Explorer desktop layer"));
    }
    Ok(ShellLayer {
        parent: search.worker,
        insert_after: null_mut(),
    })
}

struct SearchWindows {
    shell: HWND,
    worker: HWND,
}

unsafe extern "system" fn find_shell_worker(hwnd: HWND, data: LPARAM) -> i32 {
    let search = &mut *(data as *mut SearchWindows);
    let shell_class = wide("SHELLDLL_DefView");
    let worker_class = wide("WorkerW");
    let shell = FindWindowExW(hwnd, null_mut(), shell_class.as_ptr(), null());
    if shell.is_null() {
        return 1;
    }
    search.shell = shell;
    search.worker = FindWindowExW(hwnd, null_mut(), worker_class.as_ptr(), null());
    if search.worker.is_null() {
        search.worker = FindWindowExW(null_mut(), hwnd, worker_class.as_ptr(), null());
    }
    0
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn monitor_rect(hwnd: HWND, target: Option<&str>) -> AppResult<Rect> {
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
    if monitor.is_null() {
        return Err(win_error("MonitorFromWindow"));
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(monitor, &mut info.monitorInfo) == 0 {
        return Err(win_error("GetMonitorInfoW"));
    }
    if let Some(target) = target.filter(|target| !target.is_empty()) {
        let length = info
            .szDevice
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(info.szDevice.len());
        let device = String::from_utf16_lossy(&info.szDevice[..length]);
        if !device.eq_ignore_ascii_case(target) {
            return Err(format!(
                "target monitor {target} is not the control window monitor {device}"
            )
            .into());
        }
    }
    Ok(rect(info.monitorInfo.rcMonitor))
}

fn rect(value: RECT) -> Rect {
    Rect::new(
        value.left as f64,
        value.top as f64,
        (value.right - value.left) as f64,
        (value.bottom - value.top) as f64,
    )
}

unsafe fn window_frame(hwnd: HWND) -> Option<Rect> {
    let mut frame = RECT::default();
    let status = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS as u32,
        &mut frame as *mut _ as *mut _,
        size_of::<RECT>() as u32,
    );
    if status < 0 && GetWindowRect(hwnd, &mut frame) == 0 {
        return None;
    }
    Some(rect(frame))
}

unsafe fn process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || pid == 0 {
        return None;
    }
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if process.is_null() {
        return None;
    }
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    let found =
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut length)
            != 0;
    CloseHandle(process);
    if !found {
        return None;
    }
    let path = OsString::from_wide(&path[..length as usize]);
    Path::new(&path)
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
}

unsafe fn class_name(hwnd: HWND) -> Option<String> {
    let mut name = [0u16; 64];
    let length = GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32);
    if length <= 0 {
        None
    } else {
        Some(String::from_utf16_lossy(&name[..length as usize]))
    }
}

pub(super) struct Native {
    hwnd: HWND,
    parent_before: HWND,
    rect_before: RECT,
    style_before: isize,
    ex_style_before: isize,
    parent: HWND,
    #[allow(dead_code)]
    target: String,
    target_rect: Rect,
    hooks: [HWINEVENTHOOK; 2],
    shown: bool,
}

impl Native {
    pub(super) fn attach(
        control: &dyn HasWindowHandle,
        wake: Wake,
        target: Option<&str>,
    ) -> AppResult<Self> {
        let handle = control
            .window_handle()
            .map_err(|error| format!("window handle: {error:?}"))?
            .as_raw();
        let RawWindowHandle::Win32(handle) = handle else {
            return Err("Windows desktop integration needs a Win32 window handle".into());
        };
        let hwnd = handle.hwnd.get() as HWND;
        if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
            return Err("control window is not a valid HWND".into());
        }
        let target_rect = unsafe { monitor_rect(hwnd, target) }?;
        let shell = unsafe { shell_layer() }?;
        let parent_before = unsafe { GetParent(hwnd) };
        let mut rect_before = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect_before) } == 0 {
            return Err(win_error("GetWindowRect(control)"));
        }
        let style_before = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
        let ex_style_before = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };

        unsafe {
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                (style_before as u32 & !(WS_OVERLAPPEDWINDOW | WS_POPUP)) as isize
                    | WS_CHILD as isize,
            );
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                ex_style_before | (WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
            );
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
            );
            SetLayeredWindowAttributes(hwnd, 0, u8::MAX, LWA_ALPHA);
            if SetParent(hwnd, shell.parent).is_null() && GetParent(hwnd) != shell.parent {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style_before);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style_before);
                restore_position(hwnd, parent_before, rect_before);
                return Err(win_error("SetParent"));
            }
            let Some(parent_frame) = window_frame(shell.parent) else {
                SetParent(hwnd, parent_before);
                SetWindowLongPtrW(hwnd, GWL_STYLE, style_before);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style_before);
                restore_position(hwnd, parent_before, rect_before);
                return Err(win_error("GetWindowRect(shell layer)"));
            };
            let width = target_rect.width as i32;
            let height = target_rect.height as i32;
            let x = (target_rect.x - parent_frame.x) as i32;
            let y = (target_rect.y - parent_frame.y) as i32;
            if SetWindowPos(
                hwnd,
                shell.insert_after,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            ) == 0
            {
                SetParent(hwnd, parent_before);
                SetWindowLongPtrW(hwnd, GWL_STYLE, style_before);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style_before);
                restore_position(hwnd, parent_before, rect_before);
                return Err(win_error("SetWindowPos"));
            }
        }

        let mut hooks = [null_mut(); 2];
        unsafe {
            hooks[0] = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(win_event_callback),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            hooks[1] = SetWinEventHook(
                EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_LOCATIONCHANGE,
                null_mut(),
                Some(win_event_callback),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
        }
        if hooks.iter().any(|hook| hook.is_null()) {
            unsafe {
                for hook in hooks {
                    if !hook.is_null() {
                        UnhookWinEvent(hook);
                    }
                }
                SetParent(hwnd, parent_before);
                SetWindowLongPtrW(hwnd, GWL_STYLE, style_before);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style_before);
                restore_position(hwnd, parent_before, rect_before);
            }
            return Err(win_error("SetWinEventHook"));
        }
        *wake_slot()
            .lock()
            .map_err(|_| "wake callback mutex poisoned")? = Some(wake);
        Ok(Self {
            hwnd,
            parent_before,
            rect_before,
            style_before,
            ex_style_before,
            parent: shell.parent,
            target: target.unwrap_or_default().to_owned(),
            target_rect,
            hooks,
            shown: false,
        })
    }

    #[allow(dead_code)]
    pub(super) fn target(&self) -> &str {
        &self.target
    }

    pub(super) fn handles(&self) -> AppResult<(RawDisplayHandle, RawWindowHandle)> {
        if unsafe { IsWindow(self.hwnd) } == 0 {
            return Err("control window was destroyed".into());
        }
        let hwnd = NonZeroIsize::new(self.hwnd as isize).ok_or("invalid HWND")?;
        Ok((
            RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
            RawWindowHandle::Win32(Win32WindowHandle::new(hwnd)),
        ))
    }

    pub(super) fn size(&self) -> [u32; 2] {
        [
            self.target_rect.width as u32,
            self.target_rect.height as u32,
        ]
    }

    pub(super) fn refresh(&mut self) -> AppResult<DesktopEvent> {
        unsafe {
            if IsWindow(self.hwnd) == 0 || IsWindow(self.parent) == 0 {
                return Ok(DesktopEvent::TargetLost);
            }
            let target = (!self.target.is_empty()).then_some(self.target.as_str());
            let target_rect = match monitor_rect(self.hwnd, target) {
                Ok(rect) => rect,
                Err(_) => return Ok(DesktopEvent::TargetLost),
            };
            if target_rect != self.target_rect {
                let parent_frame = match window_frame(self.parent) {
                    Some(frame) => frame,
                    None => return Ok(DesktopEvent::TargetLost),
                };
                let x = (target_rect.x - parent_frame.x) as i32;
                let y = (target_rect.y - parent_frame.y) as i32;
                if SetWindowPos(
                    self.hwnd,
                    null_mut(),
                    x,
                    y,
                    target_rect.width as i32,
                    target_rect.height as i32,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                ) == 0
                {
                    return Ok(DesktopEvent::TargetLost);
                }
                self.target_rect = target_rect;
            }
            let foreground = GetForegroundWindow();
            if foreground.is_null() || IsWindowVisible(foreground) == 0 || IsIconic(foreground) != 0
            {
                return Ok(DesktopEvent::Foreground {
                    covers_target: false,
                    app_id: None,
                });
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(
                foreground,
                DWMWA_CLOAKED as u32,
                &mut cloaked as *mut _ as *mut _,
                size_of::<u32>() as u32,
            ) >= 0
                && cloaked != 0
            {
                return Ok(DesktopEvent::Foreground {
                    covers_target: false,
                    app_id: None,
                });
            }
            let shell = GetShellWindow();
            let class = class_name(foreground).unwrap_or_default();
            if foreground == shell
                || matches!(
                    class.as_str(),
                    "Progman" | "WorkerW" | "SHELLDLL_DefView" | "Shell_TrayWnd"
                )
            {
                return Ok(DesktopEvent::Foreground {
                    covers_target: false,
                    app_id: None,
                });
            }
            let frame = window_frame(foreground).ok_or_else(|| win_error("window frame"))?;
            let mut foreground_pid = 0u32;
            let mut control_pid = 0u32;
            GetWindowThreadProcessId(foreground, &mut foreground_pid);
            GetWindowThreadProcessId(self.hwnd, &mut control_pid);
            Ok(DesktopEvent::Foreground {
                covers_target: frame.covers(self.target_rect),
                app_id: if foreground_pid == control_pid {
                    None
                } else {
                    process_name(foreground)
                },
            })
        }
    }

    pub(super) fn show(&mut self) -> AppResult<()> {
        if self.shown {
            return Ok(());
        }
        unsafe {
            if IsWindow(self.hwnd) == 0
                || ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) == 0 && IsWindowVisible(self.hwnd) == 0
            {
                return Err(win_error("ShowWindow"));
            }
        }
        self.shown = true;
        Ok(())
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        unsafe {
            for hook in self.hooks {
                if !hook.is_null() {
                    UnhookWinEvent(hook);
                }
            }
            if let Ok(mut wake) = wake_slot().lock() {
                *wake = None;
            }
            if IsWindow(self.hwnd) != 0 {
                ShowWindow(self.hwnd, SW_HIDE);
                SetParent(self.hwnd, self.parent_before);
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, self.style_before);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, self.ex_style_before);
                restore_position(self.hwnd, self.parent_before, self.rect_before);
            }
        }
    }
}

unsafe fn restore_position(hwnd: HWND, parent: HWND, frame: RECT) {
    let mut points = [
        POINT {
            x: frame.left,
            y: frame.top,
        },
        POINT {
            x: frame.right,
            y: frame.bottom,
        },
    ];
    MapWindowPoints(null_mut(), parent, points.as_mut_ptr(), 2);
    SetWindowPos(
        hwnd,
        null_mut(),
        points[0].x,
        points[0].y,
        points[1].x - points[0].x,
        points[1].y - points[0].y,
        SWP_NOACTIVATE | SWP_NOZORDER,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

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
