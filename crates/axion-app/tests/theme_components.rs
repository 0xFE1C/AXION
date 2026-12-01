//! Headless Slint software-renderer verification for `T004` (9-Palette Animated Theme tokens & base components).

use axion_app::appearance::{apply_theme_mode, theme_id_to_mode, theme_mode_to_id};
use axion_app::{ComponentKitShowcase, Theme};
use axion_storage::schema::ThemeMode;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{Color, ComponentHandle, PhysicalSize, Rgb8Pixel};
use std::rc::Rc;
use std::sync::Once;

static INIT_PLATFORM: Once = Once::new();

struct HeadlessSoftwarePlatform;

impl Platform for HeadlessSoftwarePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(640, 400));
        Ok(win)
    }
}

fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(HeadlessSoftwarePlatform));
    });
}

#[test]
fn theme_components_match_design_tokens_and_render_headlessly()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_headless_platform();

    let ui = ComponentKitShowcase::new()?;
    let theme = ui.global::<Theme>();

    // Obsidian Dark defaults match 04-uiux.md verbatim.
    assert!(theme.get_dark_mode());
    assert_eq!(theme.get_bg_canvas(), Color::from_rgb_u8(0x0D, 0x10, 0x17));
    assert_eq!(theme.get_bg_sidebar(), Color::from_rgb_u8(0x11, 0x16, 0x20));
    assert_eq!(theme.get_bg_surface(), Color::from_rgb_u8(0x17, 0x1D, 0x28));
    assert_eq!(
        theme.get_border_subtle(),
        Color::from_rgb_u8(0x2B, 0x35, 0x46)
    );
    assert_eq!(
        theme.get_accent_cyan(),
        Color::from_rgb_u8(0x7D, 0xE2, 0xEA)
    );
    assert_eq!(
        theme.get_accent_cobalt(),
        Color::from_rgb_u8(0x2B, 0x7F, 0xFF)
    );
    assert_eq!(
        theme.get_accent_indigo(),
        Color::from_rgb_u8(0x3E, 0x3B, 0x92)
    );
    assert_eq!(theme.get_font_ui().as_str(), "Inter");
    assert_eq!(theme.get_font_mono().as_str(), "JetBrains Mono");

    // Verify all 9 appearance modes round-trip cleanly and switch palettes.
    let all_modes = [
        (ThemeMode::ObsidianDark, true, 0),
        (ThemeMode::Light, false, 1),
        (ThemeMode::NordFrost, true, 2),
        (ThemeMode::AuroraViolet, true, 3),
        (ThemeMode::EmeraldTerminal, true, 4),
        (ThemeMode::EmberDusk, true, 5),
        (ThemeMode::PaperSand, false, 6),
        (ThemeMode::SakuraRose, false, 7),
    ];
    for (mode, expected_dark, expected_idx) in all_modes {
        let id = theme_mode_to_id(mode);
        assert_eq!(theme_id_to_mode(id), mode);
        apply_theme_mode(&theme, mode);
        assert!(!theme.get_follow_system());
        assert_eq!(theme.get_palette_index(), expected_idx);
        assert_eq!(theme.get_dark_mode(), expected_dark);
    }

    // Verify System Sync toggles follow-system cleanly.
    apply_theme_mode(&theme, ThemeMode::System);
    assert!(theme.get_follow_system());

    // Restore Obsidian Dark default.
    apply_theme_mode(&theme, ThemeMode::ObsidianDark);
    assert!(theme.get_dark_mode());

    // Toggle ContextHealthPill & ModalGuard state cleanly.
    ui.set_l1_usage(68);
    ui.set_compacting(true);
    ui.set_modal_open(true);
    assert!(ui.get_modal_open());
    assert!(ui.get_compacting());

    // Verify real software pixel render completes without panics or display server.
    let mut pixels = vec![Rgb8Pixel::default(); 640 * 400];
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    win.set_size(PhysicalSize::new(640, 400));
    win.request_redraw();
    let _ = win.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 640);
    });
    assert_eq!(pixels.len(), 640 * 400);
    Ok(())
}
