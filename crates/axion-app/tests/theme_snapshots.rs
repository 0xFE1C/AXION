//! Nine-theme (+ System Sync light/dark) UI snapshot harness, live switch timing (< 100 ms),
//! and automated WCAG 2.1 AA contrast checks (`M0-05`, `AC-001-02`, `AC-001-06`, `NFR-001-04`, `A-008`).

use axion_app::appearance::apply_theme_mode;
use axion_app::assets::{hydrate_brand_media, resolve_assets_root};
use axion_app::{AppWindow, BrandMedia, ComponentKitShowcase, Theme};
use axion_storage::schema::ThemeMode;
use image::{Rgb, RgbImage};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{Color, ComponentHandle, PhysicalSize, Rgb8Pixel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static MOCK_CLOCK_MS: AtomicU64 = AtomicU64::new(1_000);
static SNAPSHOT_TEST_LOCK: Mutex<()> = Mutex::new(());

thread_local! {
    static ACTIVE_SOFTWARE_WINDOW: RefCell<Option<Rc<MinimalSoftwareWindow>>> =
        const { RefCell::new(None) };
    static NEXT_WINDOW_SIZE: RefCell<PhysicalSize> =
        const { RefCell::new(PhysicalSize::new(640, 400)) };
    static THREAD_PLATFORM_SET: RefCell<bool> = const { RefCell::new(false) };
}

struct SnapshotSoftwarePlatform;

impl Platform for SnapshotSoftwarePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let size = NEXT_WINDOW_SIZE.with(|s| *s.borrow());
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(size);
        ACTIVE_SOFTWARE_WINDOW.with(|slot| {
            *slot.borrow_mut() = Some(win.clone());
        });
        Ok(win)
    }

    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(MOCK_CLOCK_MS.load(Ordering::Relaxed))
    }
}

fn ensure_snapshot_platform(width: u32, height: u32) {
    NEXT_WINDOW_SIZE.with(|s| *s.borrow_mut() = PhysicalSize::new(width, height));
    THREAD_PLATFORM_SET.with(|flag| {
        if !*flag.borrow() {
            // Slint maintains platform state per thread in tests; install per test thread.
            let _ = slint::platform::set_platform(Box::new(SnapshotSoftwarePlatform));
            *flag.borrow_mut() = true;
        }
    });
}

fn active_window() -> Result<Rc<MinimalSoftwareWindow>, String> {
    ACTIVE_SOFTWARE_WINDOW
        .with(|slot| slot.borrow().clone())
        .ok_or_else(|| "no MinimalSoftwareWindow registered on this thread".to_string())
}

fn render_pixels_into(
    win: &MinimalSoftwareWindow,
    width: u32,
    height: u32,
    pixels: &mut [Rgb8Pixel],
) -> Result<(), String> {
    win.set_size(PhysicalSize::new(width, height));
    // Prime animations at current timestamp, then advance clock past the 320ms theme cross-fade.
    slint::platform::update_timers_and_animations();
    MOCK_CLOCK_MS.fetch_add(1_000, Ordering::Relaxed);
    slint::platform::update_timers_and_animations();
    win.request_redraw();
    let stride = usize::try_from(width).map_err(|err| err.to_string())?;
    win.draw_if_needed(|renderer| {
        renderer.render(pixels, stride);
    });
    Ok(())
}

fn render_rgb_image(
    win: &MinimalSoftwareWindow,
    width: u32,
    height: u32,
) -> Result<RgbImage, String> {
    let pixel_count = usize::try_from(width)
        .and_then(|w| usize::try_from(height).map(|h| w * h))
        .map_err(|err| err.to_string())?;
    let mut pixels = vec![Rgb8Pixel::default(); pixel_count];
    render_pixels_into(win, width, height, &mut pixels)?;
    let raw: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(width, height, raw)
        .ok_or_else(|| "failed to construct RgbImage from rendered buffer".to_string())
}

fn snapshots_dir() -> PathBuf {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()));
    manifest_dir
        .join("../..")
        .join("tests")
        .join("ui_snapshots")
}

/// WCAG 2.1 relative luminance for an sRGB color.
fn relative_luminance(color: Color) -> f64 {
    fn channel(c: u8) -> f64 {
        let s = f64::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.red()) + 0.7152 * channel(color.green()) + 0.0722 * channel(color.blue())
}

/// WCAG 2.1 contrast ratio `(L1 + 0.05) / (L2 + 0.05)`.
fn contrast_ratio(a: Color, b: Color) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn mean_abs_rgb_delta(a: &RgbImage, b: &RgbImage) -> f64 {
    assert_eq!(a.dimensions(), b.dimensions());
    let total_channels = f64::from(a.width() * a.height() * 3);
    let sum: u64 = a
        .as_raw()
        .iter()
        .zip(b.as_raw().iter())
        .map(|(&x, &y)| u64::from(x.abs_diff(y)))
        .sum();
    (sum as f64) / total_channels
}

struct ThemeSpec {
    slug: &'static str,
    mode: ThemeMode,
    os_prefers_dark: Option<bool>,
    expected_dark: bool,
    expected_active_index: i32,
}

const ALL_TEN_THEME_VARIANTS: &[ThemeSpec] = &[
    ThemeSpec {
        slug: "01-obsidian-dark",
        mode: ThemeMode::ObsidianDark,
        os_prefers_dark: None,
        expected_dark: true,
        expected_active_index: 0,
    },
    ThemeSpec {
        slug: "02-crisp-light",
        mode: ThemeMode::Light,
        os_prefers_dark: None,
        expected_dark: false,
        expected_active_index: 1,
    },
    ThemeSpec {
        slug: "03-nord-frost",
        mode: ThemeMode::NordFrost,
        os_prefers_dark: None,
        expected_dark: true,
        expected_active_index: 2,
    },
    ThemeSpec {
        slug: "04-aurora-violet",
        mode: ThemeMode::AuroraViolet,
        os_prefers_dark: None,
        expected_dark: true,
        expected_active_index: 3,
    },
    ThemeSpec {
        slug: "05-emerald-terminal",
        mode: ThemeMode::EmeraldTerminal,
        os_prefers_dark: None,
        expected_dark: true,
        expected_active_index: 4,
    },
    ThemeSpec {
        slug: "06-ember-dusk",
        mode: ThemeMode::EmberDusk,
        os_prefers_dark: None,
        expected_dark: true,
        expected_active_index: 5,
    },
    ThemeSpec {
        slug: "07-paper-sand",
        mode: ThemeMode::PaperSand,
        os_prefers_dark: None,
        expected_dark: false,
        expected_active_index: 6,
    },
    ThemeSpec {
        slug: "08-sakura-rose",
        mode: ThemeMode::SakuraRose,
        os_prefers_dark: None,
        expected_dark: false,
        expected_active_index: 7,
    },
    ThemeSpec {
        slug: "09-system-sync-dark",
        mode: ThemeMode::System,
        os_prefers_dark: Some(true),
        expected_dark: true,
        expected_active_index: 0,
    },
    ThemeSpec {
        slug: "10-system-sync-light",
        mode: ThemeMode::System,
        os_prefers_dark: Some(false),
        expected_dark: false,
        expected_active_index: 1,
    },
];

#[test]
fn tst_001_02_theme_switch_live_under_100ms() -> Result<(), Box<dyn std::error::Error>> {
    let _guard = match SNAPSHOT_TEST_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    const W: u32 = 920;
    const H: u32 = 540;
    ensure_snapshot_platform(W, H);
    let app = AppWindow::new()?;
    let win = active_window()?;
    let assets_root = resolve_assets_root();
    hydrate_brand_media(&app.global::<BrandMedia>(), &assets_root)?;
    app.set_active_route("home".into());

    // Warm up initial layout and font shaping once before measuring live switch latency.
    let mut pixels = vec![Rgb8Pixel::default(); (W * H) as usize];
    render_pixels_into(&win, W, H, &mut pixels)?;

    let theme = app.global::<Theme>();

    for spec in ALL_TEN_THEME_VARIANTS {
        if let Some(prefers_dark) = spec.os_prefers_dark {
            theme.invoke_set_os_color_scheme(prefers_dark);
        }
        let started = Instant::now();
        apply_theme_mode(&theme, spec.mode);
        render_pixels_into(&win, W, H, &mut pixels)?;
        let elapsed_ms = started.elapsed().as_millis();
        println!("M0-05 switch {}: {} ms", spec.slug, elapsed_ms);

        assert_eq!(
            theme.get_active_index(),
            spec.expected_active_index,
            "unexpected active palette index for {}",
            spec.slug
        );
        assert_eq!(
            theme.get_dark_mode(),
            spec.expected_dark,
            "unexpected polarity for {}",
            spec.slug
        );
        // Sample bottom-right main canvas pixel (right of sidebar) to confirm live palette repaint.
        let expected_bg = theme.get_bg_canvas();
        let sample = pixels[((H - 3) * W + (W - 3)) as usize];
        assert!(
            sample.r.abs_diff(expected_bg.red()) <= 8
                && sample.g.abs_diff(expected_bg.green()) <= 8
                && sample.b.abs_diff(expected_bg.blue()) <= 8,
            "rendered canvas pixel ({},{},{}) did not match bg-canvas ({},{},{}) for {}",
            sample.r,
            sample.g,
            sample.b,
            expected_bg.red(),
            expected_bg.green(),
            expected_bg.blue(),
            spec.slug
        );
        // Also verify sidebar corner pixel reflects live bg-sidebar token.
        let expected_sidebar = theme.get_bg_sidebar();
        let sidebar_sample = pixels[((H - 3) * W + 2) as usize];
        assert!(
            sidebar_sample.r.abs_diff(expected_sidebar.red()) <= 8
                && sidebar_sample.g.abs_diff(expected_sidebar.green()) <= 8
                && sidebar_sample.b.abs_diff(expected_sidebar.blue()) <= 8,
            "rendered sidebar pixel ({},{},{}) did not match bg-sidebar ({},{},{}) for {}",
            sidebar_sample.r,
            sidebar_sample.g,
            sidebar_sample.b,
            expected_sidebar.red(),
            expected_sidebar.green(),
            expected_sidebar.blue(),
            spec.slug
        );
        assert!(
            elapsed_ms < 100,
            "AC-001-02 budget exceeded for {}: {}ms (must be < 100ms)",
            spec.slug,
            elapsed_ms
        );
    }

    Ok(())
}

#[test]
fn tst_001_06_nine_themes_wcag_aa_contrast_and_snapshots() -> Result<(), Box<dyn std::error::Error>>
{
    let _guard = match SNAPSHOT_TEST_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    ensure_snapshot_platform(640, 400);
    let ui = ComponentKitShowcase::new()?;
    let win = active_window()?;
    let theme = ui.global::<Theme>();

    let snap_dir = snapshots_dir();
    let update_snapshots = std::env::var("AXION_UPDATE_SNAPSHOTS").ok().as_deref() == Some("1");
    if update_snapshots {
        std::fs::create_dir_all(&snap_dir)?;
    }

    let mut rendered_frames: Vec<(&'static str, RgbImage)> = Vec::new();

    for spec in ALL_TEN_THEME_VARIANTS {
        if let Some(prefers_dark) = spec.os_prefers_dark {
            theme.invoke_set_os_color_scheme(prefers_dark);
        }
        apply_theme_mode(&theme, spec.mode);

        assert_eq!(theme.get_active_index(), spec.expected_active_index);
        assert_eq!(theme.get_dark_mode(), spec.expected_dark);

        // Automated WCAG 2.1 AA contrast checks on live Theme global tokens.
        let bg_canvas = theme.get_bg_canvas();
        let bg_sidebar = theme.get_bg_sidebar();
        let bg_surface = theme.get_bg_surface();
        let bg_elevated = theme.get_bg_surface_elevated();
        let text_primary = theme.get_text_primary();
        let text_secondary = theme.get_text_secondary();
        let text_muted = theme.get_text_muted();
        let on_accent = theme.get_on_accent();
        let action_fill = theme.get_action_fill();

        let body_pairs = [
            ("text-primary / bg-canvas", text_primary, bg_canvas),
            ("text-primary / bg-sidebar", text_primary, bg_sidebar),
            ("text-primary / bg-surface", text_primary, bg_surface),
            (
                "text-primary / bg-surface-elevated",
                text_primary,
                bg_elevated,
            ),
            ("text-secondary / bg-canvas", text_secondary, bg_canvas),
            ("text-secondary / bg-sidebar", text_secondary, bg_sidebar),
            ("text-secondary / bg-surface", text_secondary, bg_surface),
            ("on-accent / action-fill", on_accent, action_fill),
        ];

        for (pair_name, fg, bg) in body_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 4.5,
                "WCAG AA body contrast failure on {} ({}): {:.2}:1 < 4.50:1",
                spec.slug,
                pair_name,
                ratio
            );
        }

        // Muted metadata labels also meet strict WCAG 2.1 AA normal-text contrast (>= 4.5:1)
        // across all 9 themes (approved at G5-M0).
        for (pair_name, fg, bg) in [
            ("text-muted / bg-canvas", text_muted, bg_canvas),
            ("text-muted / bg-surface", text_muted, bg_surface),
            ("text-muted / bg-surface-elevated", text_muted, bg_elevated),
        ] {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 4.5,
                "WCAG AA muted-text contrast failure on {} ({}): {:.2}:1 < 4.50:1",
                spec.slug,
                pair_name,
                ratio
            );
        }

        // Capture headless software-rendered snapshot for every theme variant.
        let img = render_rgb_image(&win, 640, 400)?;
        let expected_corner = Rgb([bg_canvas.red(), bg_canvas.green(), bg_canvas.blue()]);
        assert_eq!(
            *img.get_pixel(0, 0),
            expected_corner,
            "rendered snapshot canvas corner mismatch on {}",
            spec.slug
        );

        let snap_path = snap_dir.join(format!("{}.png", spec.slug));
        if update_snapshots {
            img.save(&snap_path)?;
        } else {
            assert!(
                snap_path.is_file(),
                "missing baseline UI snapshot {}; generate with AXION_UPDATE_SNAPSHOTS=1",
                snap_path.display()
            );
            let baseline = image::open(&snap_path)?.to_rgb8();
            assert_eq!(
                img.dimensions(),
                baseline.dimensions(),
                "snapshot dimensions drifted for {}",
                spec.slug
            );
            // Cross-OS font rasterizers (FreeType/DirectWrite/CoreText) can differ slightly on
            // glyph edges while palette backgrounds and chrome match identically.
            let delta = mean_abs_rgb_delta(&img, &baseline);
            assert!(
                delta < 4.0,
                "visual snapshot drift for {}: mean RGB delta {:.3} >= 4.0",
                spec.slug,
                delta
            );
        }

        rendered_frames.push((spec.slug, img));
    }

    // Verify System Sync resolves pixel-identically to Obsidian Dark (dark) and Crisp Light (light).
    assert_eq!(
        rendered_frames[8].1.as_raw(),
        rendered_frames[0].1.as_raw(),
        "09-system-sync-dark must render identically to 01-obsidian-dark"
    );
    assert_eq!(
        rendered_frames[9].1.as_raw(),
        rendered_frames[1].1.as_raw(),
        "10-system-sync-light must render identically to 02-crisp-light"
    );

    // Verify all 8 explicit palettes are visually distinct from one another.
    for i in 0..8 {
        for j in (i + 1)..8 {
            let delta = mean_abs_rgb_delta(&rendered_frames[i].1, &rendered_frames[j].1);
            assert!(
                delta > 2.0,
                "palettes {} and {} appear indistinguishable (delta {:.3})",
                rendered_frames[i].0,
                rendered_frames[j].0,
                delta
            );
        }
    }

    Ok(())
}
