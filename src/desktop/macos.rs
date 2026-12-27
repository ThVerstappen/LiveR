//! AppKit objects stay on the event-loop thread. Notifications only wake the loop.

use std::ptr::NonNull;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFStringRef;
use core_graphics::display::CGDisplay;
use core_graphics::geometry::CGRect;
use core_graphics::window::{
    copy_window_info, kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer,
    kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSBackingStoreType, NSScreen, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
    NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSNotificationCenter, NSNumber, NSObject, NSOperationQueue, NSPoint, NSRect,
    ns_string,
};
use wgpu::rwh::{
    AppKitDisplayHandle, AppKitWindowHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use super::{DesktopEvent, Rect, Wake};
use crate::AppResult;

// CGWindowLevel.h defines these keys, not the window levels themselves.
const DESKTOP_KEY: i32 = 2;
const DESKTOP_ICON_KEY: i32 = 18;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowLevelForKey(key: i32) -> i32;
}

fn wallpaper_level(desktop: i32, icons: i32) -> Option<i32> {
    desktop.checked_add(1).filter(|&level| level < icons)
}

fn current_level() -> AppResult<isize> {
    let desktop = unsafe { CGWindowLevelForKey(DESKTOP_KEY) };
    let icons = unsafe { CGWindowLevelForKey(DESKTOP_ICON_KEY) };
    wallpaper_level(desktop, icons)
        .map(|level| level as isize)
        .ok_or_else(|| "no safe window level below desktop icons".into())
}

pub(super) struct Native {
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    display: CGDisplay,
    target: String,
    size: [u32; 2],
    recheck: Arc<Recheck>,
    observers: Vec<(Retained<NSNotificationCenter>, Retained<NSObject>)>,
    warned: bool,
    pub(super) next_check: Option<Instant>,
}

impl Native {
    pub(super) fn attach(
        control: &dyn HasWindowHandle,
        wake: Wake,
        target: Option<&str>,
    ) -> AppResult<Self> {
        let mtm = MainThreadMarker::new().ok_or("AppKit requires the main thread")?;
        if !matches!(
            control.window_handle()?.as_raw(),
            RawWindowHandle::AppKit(_)
        ) {
            return Err("macOS desktop integration requires an AppKit control window".into());
        }

        let display = match target {
            Some(id) => CGDisplay::new(id.parse()?),
            None => CGDisplay::main(),
        };
        let screen = screen_for(mtm, display).ok_or("target display unavailable")?;
        let level = current_level()?;
        let frame = screen.frame();
        let content = NSRect::new(NSPoint::new(0., 0.), frame.size);
        let view = unsafe { NSView::initWithFrame(mtm.alloc(), content) };
        view.setWantsLayer(true);
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                frame,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::NSBackingStoreBuffered,
                false,
            )
        };
        // Retained owns the window, including after close().
        unsafe { window.setReleasedWhenClosed(false) };
        window.setContentView(Some(&view));
        window.setOpaque(true);
        window.setHasShadow(false);
        window.setIgnoresMouseEvents(true);
        window.setLevel(level);
        unsafe {
            window.setCanHide(false);
            window.setExcludedFromWindowsMenu(true);
            window.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
        }

        let mut native = Self {
            window,
            view,
            display,
            target: display.id.to_string(),
            size: framebuffer(&screen),
            recheck: Arc::new(Recheck {
                wake,
                deadline: Mutex::new(None),
            }),
            observers: Vec::new(),
            warned: false,
            next_check: None,
        };
        native.subscribe();
        Ok(native)
    }

    pub(super) fn target(&self) -> &str {
        &self.target
    }

    pub(super) fn handles(&self) -> AppResult<(RawDisplayHandle, RawWindowHandle)> {
        // The controller drops the Metal surface before the retained view.
        Ok((
            RawDisplayHandle::AppKit(AppKitDisplayHandle::new()),
            RawWindowHandle::AppKit(AppKitWindowHandle::new(NonNull::from(&*self.view).cast())),
        ))
    }

    pub(super) fn size(&self) -> [u32; 2] {
        self.size
    }

    pub(super) fn refresh(&mut self) -> AppResult<DesktopEvent> {
        self.next_check = None;
        let mtm = MainThreadMarker::new().ok_or("AppKit requires the main thread")?;
        let Some(screen) = screen_for(mtm, self.display) else {
            return Ok(DesktopEvent::TargetLost);
        };
        let bounds = self.display.bounds();
        if bounds.is_empty() || unsafe { self.window.level() } != current_level()? {
            return Ok(DesktopEvent::TargetLost);
        }
        if self.window.frame() != screen.frame() {
            self.window.setFrame_display(screen.frame(), false);
            if self.window.frame() != screen.frame() {
                return Ok(DesktopEvent::TargetLost);
            }
        }
        self.size = framebuffer(&screen);

        let Some(app) = (unsafe { NSWorkspace::sharedWorkspace().frontmostApplication() }) else {
            return Ok(DesktopEvent::idle());
        };
        let pid = unsafe { app.processIdentifier() };
        let app_id = unsafe { app.bundleIdentifier() }.map(|id| id.to_string());
        if pid as u32 == std::process::id()
            || matches!(
                app_id.as_deref(),
                Some("com.apple.finder" | "com.apple.dock")
            )
        {
            return Ok(DesktopEvent::idle());
        }
        let coverage = (pid > 0)
            .then(|| covers_display(pid, rect(bounds)))
            .flatten();
        // A not-yet-mapped wallpaper receives no occlusion events on in-app resizes.
        if coverage == Some(true) && !self.window.isVisible() {
            self.next_check = Some(Instant::now() + Duration::from_millis(750));
        }
        if (coverage.is_none() || app_id.is_none()) && !self.warned {
            eprintln!(
                "macOS foreground metadata incomplete. Automatic pause may miss apps. Manual pause remains available."
            );
            self.warned = true;
        }
        Ok(DesktopEvent::Foreground {
            covers_target: coverage.unwrap_or(false),
            app_id,
        })
    }

    pub(super) fn show(&mut self) -> AppResult<()> {
        let mtm = MainThreadMarker::new().ok_or("AppKit requires the main thread")?;
        let screen = screen_for(mtm, self.display).ok_or("display lost before first frame")?;
        if screen.frame() != self.window.frame()
            || unsafe { self.window.level() } != current_level()?
            || unsafe { self.window.canBecomeKeyWindow() || self.window.canBecomeMainWindow() }
        {
            return Err("unsafe wallpaper frame, level or focus before reveal".into());
        }
        // A borderless NSWindow cannot become key by default. Only order it.
        unsafe { self.window.orderBack(None) };
        Ok(())
    }

    fn subscribe(&mut self) {
        let center = unsafe { NSNotificationCenter::defaultCenter() };
        let workspace = unsafe { NSWorkspace::sharedWorkspace().notificationCenter() };
        let queue = unsafe { NSOperationQueue::mainQueue() };
        let window: &AnyObject = &self.window;
        let notifications = unsafe {
            [
                (
                    &workspace,
                    objc2_app_kit::NSWorkspaceActiveSpaceDidChangeNotification,
                    None,
                ),
                (
                    &workspace,
                    objc2_app_kit::NSWorkspaceDidActivateApplicationNotification,
                    None,
                ),
                (
                    &workspace,
                    objc2_app_kit::NSWorkspaceDidWakeNotification,
                    None,
                ),
                (
                    &workspace,
                    objc2_app_kit::NSWorkspaceScreensDidWakeNotification,
                    None,
                ),
                (
                    &workspace,
                    objc2_app_kit::NSWorkspaceScreensDidSleepNotification,
                    None,
                ),
                (
                    &center,
                    objc2_app_kit::NSApplicationDidChangeScreenParametersNotification,
                    None,
                ),
                (
                    &center,
                    objc2_app_kit::NSWindowDidChangeOcclusionStateNotification,
                    Some(window),
                ),
                (
                    &center,
                    objc2_app_kit::NSWindowDidChangeScreenNotification,
                    Some(window),
                ),
            ]
        };
        let weak = Arc::downgrade(&self.recheck);
        let callback = block2::RcBlock::new(move |_| {
            if let Some(recheck) = weak.upgrade() {
                recheck.notify();
            }
        });
        for (center, name, object) in notifications {
            let token = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    object,
                    Some(&queue),
                    &callback,
                )
            };
            self.observers.push((center.clone(), token));
        }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        for (center, token) in self.observers.drain(..) {
            unsafe { center.removeObserver(&token) };
        }
        self.window.orderOut(None);
        self.window.close();
    }
}

// Keep at most one delayed dispatch pending, even during a burst of Space changes.
// Blocks hold only weak references so detaching also cancels any future wake.
struct Recheck {
    wake: Wake,
    deadline: Mutex<Option<Instant>>,
}

impl Recheck {
    fn notify(self: &Arc<Self>) {
        const SETTLE: Duration = Duration::from_millis(600);
        (self.wake)();
        let previous = self
            .deadline
            .lock()
            .unwrap()
            .replace(Instant::now() + SETTLE);
        if previous.is_none() {
            self.schedule(SETTLE);
        }
    }

    fn schedule(self: &Arc<Self>, delay: Duration) {
        let weak = Arc::downgrade(self);
        dispatch::Queue::main().exec_after(delay, move || {
            let Some(state) = weak.upgrade() else { return };
            let mut deadline = state.deadline.lock().unwrap();
            if let Some(wait) =
                deadline.and_then(|time| time.checked_duration_since(Instant::now()))
            {
                state.schedule(wait);
            } else {
                *deadline = None;
                drop(deadline);
                (state.wake)();
            }
        });
    }
}

fn screen_for(mtm: MainThreadMarker, display: CGDisplay) -> Option<Retained<NSScreen>> {
    if display.id == 0 || !display.is_active() || display.is_asleep() {
        return None;
    }
    NSScreen::screens(mtm).iter_retained().find(|screen| {
        let description = screen.deviceDescription();
        let Some(number) = description.get(ns_string!("NSScreenNumber")) else {
            return false;
        };
        // AppKit documents NSScreenNumber as an NSNumber containing CGDirectDisplayID.
        let number = unsafe { &*(number as *const AnyObject).cast::<NSNumber>() };
        number.as_u32() == display.id
    })
}

fn framebuffer(screen: &NSScreen) -> [u32; 2] {
    let size = screen.frame().size;
    let scale = screen.backingScaleFactor();
    [size.width, size.height].map(|points| (points * scale).round() as u32)
}

fn rect(bounds: CGRect) -> Rect {
    Rect::new(
        bounds.origin.x,
        bounds.origin.y,
        bounds.size.width,
        bounds.size.height,
    )
}

fn covers_display(pid: i32, target: Rect) -> Option<bool> {
    let windows = copy_window_info(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    )?;
    let mut complete = true;
    for raw in windows.iter() {
        // CGWindowListCopyWindowInfo returns an array of CFDictionary objects.
        let info: CFDictionary = unsafe { TCFType::wrap_under_get_rule(*raw as _) };
        match window_covers(&info, pid, target) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => complete = false,
        }
    }
    complete.then_some(false)
}

fn window_covers(info: &CFDictionary, pid: i32, target: Rect) -> Option<bool> {
    let value = |key: CFStringRef| {
        let raw = info.find(key.cast::<std::ffi::c_void>())?;
        Some(unsafe { CFType::wrap_under_get_rule(*raw) })
    };
    let number = |key| value(key)?.downcast_into::<CFNumber>();
    if number(unsafe { kCGWindowOwnerPID })?.to_i32()? != pid
        || number(unsafe { kCGWindowLayer })?.to_i32()? != 0
        || number(unsafe { kCGWindowAlpha })?.to_f64()? <= 0.0
    {
        return Some(false);
    }
    let bounds = value(unsafe { kCGWindowBounds })?.downcast_into::<CFDictionary>()?;
    // CGDisplayBounds and kCGWindowBounds both use global Quartz coordinates.
    Some(rect(CGRect::from_dict_representation(&bounds)?).covers(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_foundation::string::CFString;

    #[test]
    fn wallpaper_requires_a_strict_gap() {
        assert_eq!(wallpaper_level(-100, -80), Some(-99));
        assert_eq!(wallpaper_level(-100, -99), None);
        assert_eq!(wallpaper_level(0, -1), None);
        assert_eq!(wallpaper_level(i32::MAX, i32::MAX), None);
    }

    #[test]
    fn only_visible_foreground_app_windows_can_cover_a_display() {
        let target = Rect::new(-1920., -200., 1920., 1080.);
        let check = |pid: i32, layer: i32, alpha: f64, x: f64| {
            let bounds = CFDictionary::from_CFType_pairs(&[
                (CFString::new("X"), CFNumber::from(x)),
                (CFString::new("Y"), CFNumber::from(target.y)),
                (CFString::new("Width"), CFNumber::from(target.width)),
                (CFString::new("Height"), CFNumber::from(target.height)),
            ]);
            let key = |raw| unsafe { CFString::wrap_under_get_rule(raw) };
            let info = CFDictionary::from_CFType_pairs(&[
                (
                    key(unsafe { kCGWindowOwnerPID }),
                    CFNumber::from(pid).into_CFType(),
                ),
                (
                    key(unsafe { kCGWindowLayer }),
                    CFNumber::from(layer).into_CFType(),
                ),
                (
                    key(unsafe { kCGWindowAlpha }),
                    CFNumber::from(alpha).into_CFType(),
                ),
                (key(unsafe { kCGWindowBounds }), bounds.into_CFType()),
            ]);
            window_covers(&info.into_untyped(), 12, target)
        };
        assert_eq!(check(12, 0, 1., -1920.), Some(true));
        assert_eq!(check(13, 0, 1., -1920.), Some(false));
        assert_eq!(check(12, 1, 1., -1920.), Some(false));
        assert_eq!(check(12, 0, 0., -1920.), Some(false));
        assert_eq!(check(12, 0, 1., -1921.), Some(false));
    }
}
