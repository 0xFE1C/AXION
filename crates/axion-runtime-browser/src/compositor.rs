//! Slint-to-WebView/CEF dual-backend compositing & HiDPI bounds sync (`T020`, `ADR-002`, `INV-016`).

use crate::BrowserBackend;
use serde::{Deserialize, Serialize};

/// Detected desktop display environment governing `wry` vs `CEF OSR` backend selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayEnvironment {
    Win32,
    MacOsAppKit,
    LinuxX11,
    LinuxWayland,
    Headless,
}

impl DisplayEnvironment {
    /// Probes the current OS display server (`XDG_SESSION_TYPE` on Linux).
    #[must_use]
    pub fn detect_current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Win32
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOsAppKit
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            match std::env::var("XDG_SESSION_TYPE")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "wayland" => Self::LinuxWayland,
                "x11" => Self::LinuxX11,
                _ => {
                    if std::env::var("WAYLAND_DISPLAY").is_ok() {
                        Self::LinuxWayland
                    } else if std::env::var("DISPLAY").is_ok() {
                        Self::LinuxX11
                    } else {
                        Self::Headless
                    }
                }
            }
        }
    }
}

/// Logical Slint rectangle synchronized on layout/resize events (`api.yaml` `BrowserSyncBounds`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BrowserBoundsSync {
    pub logical_x: f32,
    pub logical_y: f32,
    pub logical_width: f32,
    pub logical_height: f32,
    pub scale_factor: f32,
    pub visible: bool,
}

/// Physical OS pixel rectangle computed with HiDPI scaling (`PIT-009`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl BrowserBoundsSync {
    /// Converts logical Slint bounds into HiDPI physical pixels.
    #[must_use]
    pub fn to_physical(&self) -> PhysicalRect {
        let scale = self.scale_factor.max(0.5);
        PhysicalRect {
            x: (self.logical_x * scale).round() as i32,
            y: (self.logical_y * scale).round() as i32,
            width: ((self.logical_width * scale).round().max(0.0)) as u32,
            height: ((self.logical_height * scale).round().max(0.0)) as u32,
        }
    }
}

/// Offscreen RGBA frame buffer blitted into Slint GPU texture when using `CefOsr`.
#[derive(Debug, Clone)]
pub struct BrowserRgbaFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Selects the browser backend per `ADR-0010` (Issue `#3`):
/// - When `cdp_available` is true (primary path): `BrowserBackend::ChromiumCdp` across all OSes.
/// - When `force_offscreen` is true: `BrowserBackend::CefOsr`.
/// - When `cdp_available` is false: `WryChild` on X11/Win32/AppKit (explicitly labeled no-CDP fallback)
///   and `CefOsr` on Linux Wayland or headless environments.
#[must_use]
pub const fn select_compositing_backend_for_cdp(
    env: DisplayEnvironment,
    cdp_available: bool,
    force_offscreen: bool,
) -> BrowserBackend {
    if force_offscreen {
        return BrowserBackend::CefOsr;
    }
    if cdp_available {
        return BrowserBackend::ChromiumCdp;
    }
    match env {
        DisplayEnvironment::Win32
        | DisplayEnvironment::MacOsAppKit
        | DisplayEnvironment::LinuxX11 => BrowserBackend::WryChild,
        DisplayEnvironment::LinuxWayland | DisplayEnvironment::Headless => BrowserBackend::CefOsr,
    }
}

/// Primary backend selector per `ADR-0010` (Issue `#3`): defaults to `ChromiumCdp` on desktop
/// environments and `CefOsr` when `force_offscreen` is explicitly requested.
#[must_use]
pub const fn select_compositing_backend(
    env: DisplayEnvironment,
    force_offscreen: bool,
) -> BrowserBackend {
    select_compositing_backend_for_cdp(env, true, force_offscreen)
}

/// Stateful controller managing Slint <-> WebView/CEF bounds sync, modal z-order hiding
/// (`INV-016`), and graceful fallback to offscreen textures.
#[derive(Debug)]
pub struct BrowserSurfaceController {
    backend: BrowserBackend,
    current_url: String,
    bounds: BrowserBoundsSync,
    modal_overlay_open: bool,
    latest_osr_frame: Option<BrowserRgbaFrame>,
}

impl BrowserSurfaceController {
    /// Initializes a browser surface controller with `ChromiumCdp` as primary (`ADR-0010`, Issue `#3`).
    #[must_use]
    pub fn new(env: DisplayEnvironment, force_offscreen: bool) -> Self {
        Self::with_cdp_availability(env, true, force_offscreen)
    }

    /// Initializes a browser surface controller specifying whether CDP is available.
    #[must_use]
    pub fn with_cdp_availability(
        env: DisplayEnvironment,
        cdp_available: bool,
        force_offscreen: bool,
    ) -> Self {
        Self {
            backend: select_compositing_backend_for_cdp(env, cdp_available, force_offscreen),
            current_url: "about:blank".to_string(),
            bounds: BrowserBoundsSync {
                logical_x: 0.0,
                logical_y: 0.0,
                logical_width: 480.0,
                logical_height: 640.0,
                scale_factor: 1.0,
                visible: true,
            },
            modal_overlay_open: false,
            latest_osr_frame: None,
        }
    }

    /// Returns whether the active backend is primary `ChromiumCdp` (`ADR-0010`).
    #[must_use]
    pub const fn is_cdp_primary(&self) -> bool {
        matches!(self.backend, BrowserBackend::ChromiumCdp)
    }

    /// Returns the active compositing backend.
    #[must_use]
    pub const fn backend(&self) -> BrowserBackend {
        self.backend
    }

    /// Updates synchronized Slint viewport bounds & returns exact physical pixels.
    pub fn sync_bounds(&mut self, bounds: BrowserBoundsSync) -> PhysicalRect {
        self.bounds = bounds;
        bounds.to_physical()
    }

    /// Enforces `INV-016`: opening any modal/Settings/CommandPalette immediately hides
    /// native child WebView windows so they never bleed over Slint chrome (`PIT-008`).
    pub fn set_modal_overlay_open(&mut self, open: bool) {
        self.modal_overlay_open = open;
    }

    /// Returns whether the native OS child window should currently be shown.
    #[must_use]
    pub const fn native_child_visible(&self) -> bool {
        matches!(self.backend, BrowserBackend::WryChild)
            && self.bounds.visible
            && !self.modal_overlay_open
    }

    /// Gracefully transitions from failed native child attach to `CefOsr` offscreen streaming.
    pub fn fallback_to_offscreen(&mut self) -> BrowserBackend {
        self.backend = BrowserBackend::CefOsr;
        self.backend
    }

    /// Updates the current navigated URL.
    pub fn set_url(&mut self, url: impl Into<String>) {
        self.current_url = url.into();
    }

    /// Returns the currently loaded URL.
    #[must_use]
    pub fn current_url(&self) -> &str {
        &self.current_url
    }

    /// Pushes a decoded RGBA offscreen texture frame (latest-frame-wins, `PIT-004`).
    pub fn push_osr_frame(&mut self, frame: BrowserRgbaFrame) {
        self.latest_osr_frame = Some(frame);
    }

    /// Borrows the most recent offscreen RGBA frame ready for Slint `SharedPixelBuffer`.
    #[must_use]
    pub fn latest_osr_frame(&self) -> Option<&BrowserRgbaFrame> {
        self.latest_osr_frame.as_ref()
    }
}
