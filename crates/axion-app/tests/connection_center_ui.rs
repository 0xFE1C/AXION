//! Feature 024 UI Acceptance Test (`AC-024-05`, `TST-024-05`, `REQ-024-05`).
//!
//! Renders the Connection Center inside `AppWindow` -> `SettingsView` (`active-section = "connections"`),
//! verifies alignment between `CapabilityFile` and `PlaybookRegistry` (5 v1 release-blocking providers;
//! Kimi and Z.ai supported but non-blocking), tests `Try Next Level` / `Run 7-Step Diagnostics` /
//! `Wire It Yourself` controls, and writes a real headless screenshot to
//! `.specs/quality/evidence/m3/m3-connection-center.png`.

#![allow(clippy::expect_used)]

use axion_app::{AppWindow, ConnectionLevelItemModel, ProviderListItemModel};
use axion_providers::capability_file::compiled_in_default_capability_file;
use axion_providers::connections::{
    ComplianceBadge, ConnectionCenter, EXCLUDED_L6_L7_REASON, LevelHealthState,
};
use axion_providers::playbooks::PlaybookRegistry;
use image::{ImageBuffer, Rgb};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{Model, ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Once;

static INIT_PLATFORM: Once = Once::new();

thread_local! {
    static LAST_WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct M3ConnectionCenterPlatform;

impl Platform for M3ConnectionCenterPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(1280, 820));
        LAST_WIN.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(M3ConnectionCenterPlatform));
    });
}

fn render_frame(win: &Rc<MinimalSoftwareWindow>, w: u32, h: u32) -> Vec<Rgb8Pixel> {
    win.set_size(PhysicalSize::new(w, h));
    win.request_redraw();
    let mut pixels = vec![Rgb8Pixel::default(); (w * h) as usize];
    let _ = win.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, w as usize);
    });
    pixels
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

#[test]
fn tst_024_05_connection_center_renders_release_list_and_nonblocking_kimi_zai() {
    ensure_headless_platform();

    let cap = compiled_in_default_capability_file();
    let cc = ConnectionCenter::from_capability_file(&cap, false);
    let registry =
        PlaybookRegistry::load_from_dir(&repo_root().join(".specs/plan/providers"), cap.revision)
            .expect("load 9 playbooks");

    // Verify release-blocking list matches between CapabilityFile and PlaybookRegistry (`AC-024-05`).
    let mut cap_release: Vec<&str> = cap
        .providers
        .iter()
        .filter(|p| p.release_blocking)
        .map(|p| p.provider_id.as_str())
        .collect();
    cap_release.sort_unstable();
    let mut pb_release = registry.release_blocking_ids();
    pb_release.sort_unstable();
    assert_eq!(
        cap_release,
        vec!["anthropic", "gemini", "ollama", "openai", "openrouter"]
    );
    assert_eq!(cap_release, pb_release);

    // Kimi and Z.ai MUST be present as supported, NOT release-blocking in v1.
    let kimi_pb = registry.get("kimi").expect("kimi playbook");
    let zai_pb = registry.get("zai").expect("zai playbook");
    assert!(!kimi_pb.release_blocking);
    assert!(!zai_pb.release_blocking);
    assert!(kimi_pb.release_status_label.contains("non-blocking"));
    assert!(zai_pb.release_status_label.contains("non-blocking"));

    // Instantiate headless AppWindow on Settings -> Connection Center.
    let app = AppWindow::new().expect("create AppWindow");
    app.set_active_route(SharedString::from("settings"));
    app.set_settings_active_section(SharedString::from("connections"));

    let provider_items: Vec<ProviderListItemModel> = registry
        .playbooks
        .iter()
        .map(|pb| ProviderListItemModel {
            provider_id: SharedString::from(pb.provider_id.as_str()),
            display_name: SharedString::from(pb.display_name.as_str()),
            is_custom: pb.provider_id == "token-harbor",
            enabled: pb.provider_id != "token-harbor",
            health_state: SharedString::from(if pb.release_blocking { "ok" } else { "warn" }),
        })
        .collect();
    app.set_cc_providers(ModelRc::new(VecModel::from(provider_items)));

    // Bind Kimi / Moonshot AI onto the Connection Center detail pane.
    let kimi_levels: Vec<ConnectionLevelItemModel> = cc
        .levels_for_provider("kimi")
        .into_iter()
        .map(|lvl| {
            let technique = kimi_pb
                .matrix_rows
                .iter()
                .find(|r| r.level == lvl.level.code())
                .map_or_else(|| lvl.level.label().to_string(), |r| r.technique.clone());
            let health_str = if lvl.badge == ComplianceBadge::Unavailable {
                "unavailable"
            } else {
                match lvl.health {
                    LevelHealthState::Healthy => "ok",
                    LevelHealthState::ManualOnly => "manual",
                    LevelHealthState::Failed => "error",
                    LevelHealthState::Degraded => "warn",
                    LevelHealthState::Untested => "unknown",
                }
            };
            ConnectionLevelItemModel {
                level_code: SharedString::from(lvl.level.code()),
                technique: SharedString::from(technique),
                compliance_badge: SharedString::from(format!("{:?}", lvl.badge)),
                health_state: SharedString::from(health_str),
                last_verified: SharedString::from(kimi_pb.last_verified_date.as_str()),
                source_link: SharedString::from(lvl.source_link.as_str()),
            }
        })
        .collect();

    assert_eq!(kimi_levels.len(), 6, "L0..L5 only; zero L6/L7");
    app.set_cc_selected_provider_id(SharedString::from("kimi"));
    app.set_cc_selected_provider_name(SharedString::from(kimi_pb.display_name.as_str()));
    app.set_cc_levels(ModelRc::new(VecModel::from(kimi_levels)));
    app.set_cc_release_badge(SharedString::from(kimi_pb.release_status_label.as_str()));
    app.set_cc_last_verified(SharedString::from(kimi_pb.last_verified_date.as_str()));
    app.set_cc_serving_account(SharedString::from("Moonshot API Key (L2)"));
    app.set_cc_playbook_instructions(SharedString::from(kimi_pb.instructions_summary.as_str()));
    app.set_cc_disclosure_text(SharedString::from(format!(
        "{} {}",
        kimi_pb.disclosure_summary, EXCLUDED_L6_L7_REASON
    )));

    // Verify all Connection Center callbacks are wired (`REQ-024-05`).
    let try_next_hits = Rc::new(Cell::new(0usize));
    let diag_hits = Rc::new(Cell::new(0usize));
    let wire_hits = Rc::new(Cell::new(0usize));
    {
        let c = try_next_hits.clone();
        app.on_cc_try_next_level(move |_| c.set(c.get() + 1));
    }
    {
        let c = diag_hits.clone();
        app.on_cc_run_diagnostics(move |_| c.set(c.get() + 1));
    }
    {
        let c = wire_hits.clone();
        app.on_cc_wire_it_yourself(move |_| c.set(c.get() + 1));
    }

    app.invoke_cc_try_next_level(SharedString::from("kimi"));
    app.invoke_cc_run_diagnostics(SharedString::from("kimi"));
    app.invoke_cc_wire_it_yourself(SharedString::from("kimi"));
    assert_eq!(try_next_hits.get(), 1);
    assert_eq!(diag_hits.get(), 1);
    assert_eq!(wire_hits.get(), 1);
    assert_eq!(app.get_cc_providers().row_count(), 9);
    assert_eq!(app.get_cc_levels().row_count(), 6);

    // Render and persist headless Connection Center screenshot for visual inspection.
    let win = LAST_WIN
        .with(|slot| slot.borrow().clone())
        .expect("captured software window");
    let pixels = render_frame(&win, 1280, 820);
    let unique_colors: std::collections::HashSet<(u8, u8, u8)> =
        pixels.iter().map(|p| (p.r, p.g, p.b)).collect();
    assert!(
        unique_colors.len() > 20,
        "rendered Connection Center must contain visible UI chrome, got {} colors",
        unique_colors.len()
    );

    let out_path = repo_root().join(".specs/quality/evidence/m3/m3-connection-center.png");
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).expect("mkdir evidence/m3");
    }
    let mut img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(1280, 820);
    for (idx, px) in pixels.iter().enumerate() {
        let x = u32::try_from(idx % 1280).expect("x");
        let y = u32::try_from(idx / 1280).expect("y");
        img.put_pixel(x, y, Rgb([px.r, px.g, px.b]));
    }
    img.save(&out_path).expect("save Connection Center PNG");
}
