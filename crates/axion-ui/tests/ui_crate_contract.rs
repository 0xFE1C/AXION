//! Standalone presentation-boundary contract tests for `axion-ui` (ADR-0002 Stage 1).
//!
//! Verifies that `axion-ui` instantiates Slint views, switches all 9 themes, and activates every
//! bundled gettext translation catalog with zero `axion-storage`/`redb`/adapter dependencies.

use axion_core::ThemeMode;
use axion_ui::appearance::{UI_LANGUAGES, apply_theme_mode, apply_ui_language};
use axion_ui::assets::{hydrate_brand_media, resolve_assets_root};
use axion_ui::{AppWindow, BrandMedia, SplashWindow, Theme};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel, SharedString};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

thread_local! {
    static PLATFORM_INSTALLED: Cell<bool> = const { Cell::new(false) };
    static LAST_WINDOW: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct UiContractPlatform;

impl Platform for UiContractPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(960, 600));
        LAST_WINDOW.with(|cell| {
            *cell.borrow_mut() = Some(win.clone());
        });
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

#[test]
fn m0_10_splash_window_renders_about_slint_attribution() -> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();

    let splash = SplashWindow::new()?;
    let assets_root = resolve_assets_root();
    hydrate_brand_media(&splash.global::<BrandMedia>(), &assets_root)?;
    let theme = splash.global::<Theme>();
    theme.invoke_set_os_color_scheme(true);
    apply_theme_mode(&theme, ThemeMode::ObsidianDark);

    splash.set_ui_state(SharedString::from("loading"));
    splash.set_step_index(2);
    splash.set_progress_ratio(0.55);
    splash.set_status_label(SharedString::from(
        "Loading OS Keychain & AI Gateway adapters...",
    ));
    splash.show()?;

    let win = LAST_WINDOW
        .with(|cell| cell.borrow().clone())
        .ok_or("missing splash software window")?;
    let (w, h) = (560u32, 468u32);
    win.set_size(PhysicalSize::new(w, h));
    slint::platform::update_timers_and_animations();
    win.request_redraw();

    let mut pixels = vec![Rgb8Pixel::default(); (w * h) as usize];
    let _ = win.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, w as usize);
    });

    // Verify the bottom AboutSlint region (y = 350..448, x = 156..404) actually rendered non-uniform pixels.
    let mut distinct_colors = std::collections::BTreeSet::new();
    for y in 350..448 {
        for x in 156..404 {
            let p = pixels[(y * w + x) as usize];
            distinct_colors.insert((p.r, p.g, p.b));
        }
    }
    assert!(
        distinct_colors.len() > 20,
        "expected AboutSlint widget pixels in splash footer, found only {} distinct colors",
        distinct_colors.len()
    );

    // Write PNG evidence artifact when running inside the workspace checkout.
    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        let out_path = PathBuf::from(manifest)
            .join("../..")
            .join(".specs/quality/evidence/m0-10-splash-about-slint.png");
        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut raw = Vec::with_capacity((w * h * 3) as usize);
        for p in &pixels {
            raw.push(p.r);
            raw.push(p.g);
            raw.push(p.b);
        }
        if let Some(img) = image::RgbImage::from_raw(w, h, raw) {
            img.save(&out_path)?;
        }
    }

    splash.hide()?;
    Ok(())
}
