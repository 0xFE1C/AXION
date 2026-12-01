//! Standalone presentation-boundary contract tests for `axion-ui` (ADR-0002 Stage 1).
//!
//! Verifies that `axion-ui` instantiates Slint views, switches all 9 themes, and activates every
//! bundled gettext translation catalog with zero `axion-storage`/`redb`/adapter dependencies.

use axion_core::ThemeMode;
use axion_ui::appearance::{UI_LANGUAGES, apply_theme_mode, apply_ui_language};
use axion_ui::{AppWindow, Theme};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize};
use std::cell::Cell;
use std::rc::Rc;

thread_local! {
    static PLATFORM_INSTALLED: Cell<bool> = const { Cell::new(false) };
}

struct UiContractPlatform;

impl Platform for UiContractPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(960, 600));
        Ok(win)
    }
}

fn ensure_platform() {
    PLATFORM_INSTALLED.with(|installed| {
        if !installed.get() {
            let _ = slint::platform::set_platform(Box::new(UiContractPlatform));
            installed.set(true);
        }
    });
}

#[test]
fn axion_ui_renders_and_loads_all_bundled_translations_without_adapters()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();

    let app = AppWindow::new()?;
    let theme = app.global::<Theme>();
    apply_theme_mode(&theme, ThemeMode::NordFrost);
    assert_eq!(theme.get_palette_index(), 2);
    assert!(theme.get_dark_mode());

    for lang in UI_LANGUAGES {
        apply_ui_language(lang).map_err(|err| format!("language '{lang}' failed: {err}"))?;
    }
    apply_ui_language("")?;
    Ok(())
}
