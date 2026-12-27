//! Linux desktop integration.
//!
//! The first Linux build keeps the compositor boundary explicit.  A real
//! layer-shell surface must own a Wayland event queue and an IPC subscription
//! for the lifetime of the renderer.  Those resources are not available from
//! the current shared `Desktop` contract, so this backend fails closed rather
//! than falling back to an ordinary application window.

use super::{DesktopEvent, Wake};
use crate::AppResult;
use std::error::Error;
use std::fmt;
use wgpu::rwh::{HasWindowHandle, RawDisplayHandle, RawWindowHandle};

#[allow(dead_code)]
const UNSUPPORTED: &str =
    "Sway layer-shell integration is unavailable in this build; preview-only mode is required";

#[allow(dead_code)]
#[derive(Debug)]
struct Unsupported;

impl fmt::Display for Unsupported {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(UNSUPPORTED)
    }
}

impl Error for Unsupported {}

/// Native Sway state reserved for the Wayland layer-shell implementation.
///
/// Keeping this state type small makes the unsupported path deterministic and
/// gives the controller the same ownership boundary as the other platforms.
#[allow(dead_code)]
pub(super) struct Native {
    target: String,
    size: [u32; 2],
    _wake: Wake,
}

#[allow(dead_code)]
impl Native {
    pub(super) fn attach(
        control: &dyn HasWindowHandle,
        _wake: Wake,
        target: Option<&str>,
    ) -> AppResult<Self> {
        // Validate the control handle before reporting the platform capability.
        // This keeps malformed controls from being silently accepted by a
        // future implementation of the layer-shell path.
        control.window_handle()?;
        let _target = target.ok_or_else(|| Box::new(Unsupported) as Box<dyn Error>)?;
        Err(Box::new(Unsupported))
    }

    pub(super) fn target(&self) -> &str {
        &self.target
    }

    pub(super) fn handles(&self) -> AppResult<(RawDisplayHandle, RawWindowHandle)> {
        Err(Box::new(Unsupported))
    }

    pub(super) fn size(&self) -> [u32; 2] {
        self.size
    }

    pub(super) fn refresh(&mut self) -> AppResult<DesktopEvent> {
        Err(Box::new(Unsupported))
    }

    pub(super) fn show(&mut self) -> AppResult<()> {
        Err(Box::new(Unsupported))
    }
}

impl Drop for Native {
    fn drop(&mut self) {}
}
