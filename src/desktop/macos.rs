#![cfg(target_os = "macos")]

//! AppKit desktop integration.
//!
//! All entry points in this file are called by the event-loop thread.  The only
//! work performed by the notification blocks is waking that event loop.

use std::ffi::c_void;
use std::ptr::NonNull;

use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_graphics::window::{
    copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowListOptionOnScreenOnly,
    kCGWindowOwnerPID,
};
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBackingStoreType, NSRunningApplication, NSScreen, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSNotificationCenter, NSObject, NSOperationQueue, NSPoint, NSRect,
    is_main_thread,
};
use wgpu::rwh::{
    AppKitDisplayHandle, AppKitWindowHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use super::{DesktopEvent, Wake};
use crate::AppResult;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowLevelForKey(key: i32) -> i32;
}

/// The AppKit window and view must stay alive for as long as wgpu may use the
/// raw view pointer.  This type is therefore deliberately main-thread-only.
pub(super) struct Native {
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    screen: Retained<NSScreen>,
    target: String,
    wake: Wake,
    observers: Vec<Retained<NSObject>>,
}

impl Native {
    pub(super) fn attach(
        control: &dyn HasWindowHandle,
        wake: Wake,
        target: Option<&str>,
    ) -> AppResult<Self> {
        if !is_main_thread() {
            return Err("AppKit integration must be attached on the main thread".into());
        }

        // Checking this also makes an unsupported window backend fail before we
        // create an AppKit window that the caller cannot use.
        let handle = control
            .window_handle()
            .map_err(|error| format!("cannot read AppKit control handle: {error:?}"))?;
        if !matches!(handle.as_raw(), RawWindowHandle::AppKit(_)) {
            return Err("macOS desktop integration requires an AppKit window handle".into());
        }

        let mtm = MainThreadMarker::new().ok_or("AppKit main-thread marker unavailable")?;
        let (screen, target_name) = select_screen(mtm, target)?;
        let frame = screen.frame();
        let content_frame = NSRect::new(NSPoint::new(0., 0.), frame.size);
        let view = unsafe { NSView::initWithFrame(mtm.alloc(), content_frame) };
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
        window.setContentView(Some(&view));
        window.setOpaque(true);
        window.setHasShadow(false);
        window.setIgnoresMouseEvents(true);
        unsafe { window.setReleasedWhenClosed(false) };
        // Keep the wallpaper between the desktop and desktop icons.  Core
        // Graphics supplies the level rather than relying on a hard-coded SDK
        // value.
        let desktop_level = unsafe { CGWindowLevelForKey(2) };
        window.setLevel(desktop_level as isize);
        unsafe {
            window.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
        }
        let mut native = Self {
            window,
            view,
            screen,
            target: target.map_or(target_name, str::to_owned),
            wake,
            observers: Vec::new(),
        };
        native.subscribe();
        Ok(native)
    }

    #[allow(dead_code)]
    pub(super) fn target(&self) -> &str {
        &self.target
    }

    pub(super) fn handles(&self) -> AppResult<(RawDisplayHandle, RawWindowHandle)> {
        let ptr = NonNull::new(self.view.as_ref() as *const NSView as *mut c_void)
            .ok_or("AppKit view pointer is null")?;
        Ok((
            RawDisplayHandle::AppKit(AppKitDisplayHandle::new()),
            RawWindowHandle::AppKit(AppKitWindowHandle::new(ptr)),
        ))
    }

    pub(super) fn size(&self) -> [u32; 2] {
        let frame = self.screen.frame();
        let scale = self.screen.backingScaleFactor();
        [
            pixel_size(frame.size.width, scale),
            pixel_size(frame.size.height, scale),
        ]
    }

    pub(super) fn refresh(&mut self) -> AppResult<DesktopEvent> {
        let mtm = MainThreadMarker::new().ok_or("AppKit main-thread marker unavailable")?;
        let (screen, _) = match select_screen(mtm, Some(&self.target)) {
            Ok(value) => value,
            Err(_) => return Ok(DesktopEvent::TargetLost),
        };
        self.screen = screen;
        let frame = self.screen.frame();
        self.window.setFrame_display(frame, false);

        let app = unsafe { NSWorkspace::sharedWorkspace().frontmostApplication() };
        let current_pid = unsafe { NSRunningApplication::currentApplication().processIdentifier() };
        let app_is_self = app
            .as_ref()
            .is_some_and(|app| unsafe { app.processIdentifier() == current_pid });
        let app_id = app
            .as_ref()
            .and_then(|app| unsafe { app.bundleIdentifier() });
        let app_id = app_id.map(|id| id.to_string());
        let target_origin = frame.origin;
        let target_size = frame.size;
        let covers_target = app
            .as_ref()
            .map(|app| unsafe { app.processIdentifier() })
            .is_some_and(|pid| {
                window_list_covers_target(
                    pid,
                    target_origin.x,
                    target_origin.y,
                    target_size.width,
                    target_size.height,
                )
            });
        let is_desktop_owner = app_is_self
            || app_id
                .as_deref()
                .is_some_and(|id| id == "com.apple.finder" || id == "com.apple.dock");
        Ok(match app_id {
            Some(app_id) if !is_desktop_owner => DesktopEvent::Foreground {
                covers_target,
                app_id: Some(app_id),
            },
            _ => DesktopEvent::idle(),
        })
    }

    pub(super) fn show(&mut self) -> AppResult<()> {
        unsafe { self.window.orderBack(None) };
        Ok(())
    }

    fn subscribe(&mut self) {
        let center = unsafe { NSNotificationCenter::defaultCenter() };
        let queue = unsafe { NSOperationQueue::mainQueue() };
        let wake = self.wake.clone();
        let names = unsafe {
            [
                Some(objc2_app_kit::NSWorkspaceActiveSpaceDidChangeNotification),
                Some(objc2_app_kit::NSWorkspaceDidActivateApplicationNotification),
                Some(objc2_app_kit::NSApplicationDidChangeScreenParametersNotification),
                Some(objc2_app_kit::NSWindowDidChangeOcclusionStateNotification),
            ]
        };
        for name in names {
            let wake = wake.clone();
            let callback = block2::RcBlock::new(move |_| wake());
            let observer = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    name,
                    None,
                    Some(&queue),
                    &callback,
                )
            };
            self.observers.push(observer);
        }
    }
}

fn window_list_covers_target(pid: i32, x: f64, y: f64, width: f64, height: f64) -> bool {
    let Some(windows) = copy_window_info(kCGWindowListOptionOnScreenOnly, kCGNullWindowID) else {
        return false;
    };
    let owner_key = unsafe { kCGWindowOwnerPID as *const c_void };
    let bounds_key = unsafe { kCGWindowBounds as *const c_void };
    let x_key = CFString::from_static_string("X");
    let y_key = CFString::from_static_string("Y");
    let width_key = CFString::from_static_string("Width");
    let height_key = CFString::from_static_string("Height");

    windows.iter().any(|raw| {
        let dictionary: CFDictionary = unsafe { TCFType::wrap_under_get_rule(*raw as _) };
        let owner = dictionary
            .find(owner_key)
            .and_then(|value| {
                unsafe { CFType::wrap_under_get_rule(*value as _) }.downcast::<CFNumber>()
            })
            .and_then(|value| value.to_i32());
        if owner != Some(pid) {
            return false;
        }
        let Some(bounds) = dictionary.find(bounds_key).and_then(|value| unsafe {
            CFType::wrap_under_get_rule(*value as _).downcast::<CFDictionary>()
        }) else {
            return false;
        };
        let window_x = bounds
            .find(x_key.as_CFTypeRef())
            .and_then(|value| {
                unsafe { CFType::wrap_under_get_rule(*value as _) }.downcast::<CFNumber>()
            })
            .and_then(|value| value.to_f64());
        let window_y = bounds
            .find(y_key.as_CFTypeRef())
            .and_then(|value| {
                unsafe { CFType::wrap_under_get_rule(*value as _) }.downcast::<CFNumber>()
            })
            .and_then(|value| value.to_f64());
        let window_width = bounds
            .find(width_key.as_CFTypeRef())
            .and_then(|value| {
                unsafe { CFType::wrap_under_get_rule(*value as _) }.downcast::<CFNumber>()
            })
            .and_then(|value| value.to_f64());
        let window_height = bounds
            .find(height_key.as_CFTypeRef())
            .and_then(|value| {
                unsafe { CFType::wrap_under_get_rule(*value as _) }.downcast::<CFNumber>()
            })
            .and_then(|value| value.to_f64());
        window_x.is_some_and(|value| value <= x)
            && window_y.is_some_and(|value| value <= y)
            && window_width.is_some_and(|value| value >= width)
            && window_height.is_some_and(|value| value >= height)
    })
}

impl Drop for Native {
    fn drop(&mut self) {
        if let Some(center) = unsafe { Some(NSNotificationCenter::defaultCenter()) } {
            for observer in self.observers.drain(..) {
                unsafe { center.removeObserver(&observer) };
            }
        }
        self.window.orderOut(None);
        self.window.close();
    }
}

fn select_screen(
    mtm: MainThreadMarker,
    target: Option<&str>,
) -> AppResult<(Retained<NSScreen>, String)> {
    let screens = NSScreen::screens(mtm);
    if screens.is_empty() {
        return Err("macOS reported no active screens".into());
    }
    if let Some(target) = target {
        if let Ok(index) = target.parse::<usize>()
            && let Some(screen) = screens.get(index)
        {
            return Ok((retain_screen(screen), index.to_string()));
        }
        for index in 0..screens.len() {
            let screen = screens.get(index).expect("screen index from NSArray");
            let name = unsafe { screen.localizedName() }.to_string();
            if name == target {
                return Ok((retain_screen(screen), name));
            }
        }
        return Err(format!("target display '{target}' is unavailable").into());
    }
    let screen = NSScreen::mainScreen(mtm).or_else(|| screens.first_retained());
    screen
        .map(|screen| {
            let name = unsafe { screen.localizedName() }.to_string();
            (screen, name)
        })
        .ok_or_else(|| "macOS reported no main screen".into())
}

fn retain_screen(screen: &NSScreen) -> Retained<NSScreen> {
    // NSScreen is main-thread-only and the NSArray borrow ends at return.
    unsafe { Retained::retain(screen as *const NSScreen as *mut NSScreen) }
        .expect("NSScreen unexpectedly became null")
}

fn pixel_size(points: f64, scale: f64) -> u32 {
    (points * scale).round().clamp(1.0, u32::MAX as f64) as u32
}
