//! Integration tests for `T020`: Slint-to-WebView HiDPI bounds sync, `INV-016` modal z-order
//! guard, Wayland automatic `CefOsr` fallback, and CDP command framing.

use axion_runtime_browser::BrowserBackend;
use axion_runtime_browser::cdp::CdpSessionBridge;
use axion_runtime_browser::compositor::{
    BrowserBoundsSync, BrowserRgbaFrame, BrowserSurfaceController, DisplayEnvironment,
};

#[test]
fn browser_compositing_syncs_hidpi_enforces_modal_guard_and_falls_back_on_wayland() {
    // 1. X11 / Win32 / macOS uses native WryChild and tracks logical * scale_factor.
    let mut x11_ctrl = BrowserSurfaceController::new(DisplayEnvironment::LinuxX11, false);
    assert_eq!(x11_ctrl.backend(), BrowserBackend::WryChild);
    assert!(x11_ctrl.native_child_visible());

    let phys = x11_ctrl.sync_bounds(BrowserBoundsSync {
        logical_x: 100.0,
        logical_y: 40.0,
        logical_width: 480.0,
        logical_height: 700.0,
        scale_factor: 1.5,
        visible: true,
    });
    assert_eq!(phys.x, 150);
    assert_eq!(phys.y, 60);
    assert_eq!(phys.width, 720);
    assert_eq!(phys.height, 1050);

    // INV-016: Opening Command Palette / Settings modal hides native child immediately.
    x11_ctrl.set_modal_overlay_open(true);
    assert!(!x11_ctrl.native_child_visible());
    x11_ctrl.set_modal_overlay_open(false);
    assert!(x11_ctrl.native_child_visible());

    // 2. Wayland automatically chooses CEF/CDP Offscreen Texture streaming without erroring.
    let mut wayland_ctrl = BrowserSurfaceController::new(DisplayEnvironment::LinuxWayland, false);
    assert_eq!(wayland_ctrl.backend(), BrowserBackend::CefOsr);
    assert!(!wayland_ctrl.native_child_visible());

    wayland_ctrl.push_osr_frame(BrowserRgbaFrame {
        width: 2,
        height: 2,
        rgba: vec![255; 16],
    });
    assert_eq!(wayland_ctrl.latest_osr_frame().map(|f| f.width), Some(2));

    // 3. CDP command framing.
    let cdp = CdpSessionBridge::default();
    let nav = cdp.cmd_navigate("http://localhost:5173");
    assert_eq!(nav["method"], "Page.navigate");
    assert_eq!(nav["params"]["url"], "http://localhost:5173");
}
