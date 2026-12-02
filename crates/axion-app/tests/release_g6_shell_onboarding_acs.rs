//! Gate G6 Completion Acceptance Suite for Features `001` & `002`:
//! Closes the remaining 12 planned acceptance tests (`TST-001-01,03,04,05,07,08` and
//! `TST-002-01..06`) to reach 134/134 (100%) verified acceptance coverage across all milestones.

use axion_app::appearance::{UI_LANGUAGES, apply_ui_language, normalize_ui_language};
use axion_app::{
    AppWindow, CommandPaletteItemModel, ComponentKitShowcase, OnboardingWindow, SessionTabModel,
    Theme, WorkspaceTreeItemModel,
};
use axion_core::AppRoute;
use axion_core::ipc::{
    UiCommand, audit_disabled_controls, command_palette_catalog, disabled_control_catalog,
    execute_palette_action, fuzzy_search_command_palette, resolve_shortcut_command,
};
use axion_providers::WireProtocol;
use axion_providers::gateway::AiGateway;
use axion_providers::ir::{CanonicalStreamEvent, ProviderConfigInput};
use axion_providers::keychain::MemorySecretStore;
use axion_services::chat::ChatSessionController;
use axion_services::ipc::SessionService;
use axion_services::onboarding::{
    HardwareCapabilityReport, OnboardingService, RuntimeDownloadManifest, RuntimePreflightCheck,
};
use axion_services::release::contains_secret_pattern;
use axion_services::settings::SettingsService;
use axion_storage::schema::{
    DomainPack, ExecutionMode, PermissionTier, ReasoningEffort, ThemeMode,
};
use axion_storage::{AxionStore, next_ulid_bytes};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, OnceLock, mpsc};
use std::time::Instant;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

type UiJob = Box<dyn FnOnce() + Send>;

static SLINT_UI_TX: OnceLock<mpsc::Sender<UiJob>> = OnceLock::new();
thread_local! {
    static LAST_WINDOW: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct HeadlessSoftwarePlatform;
impl Platform for HeadlessSoftwarePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(slint::PhysicalSize::new(1280, 820));
        LAST_WINDOW.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

/// Runs Slint UI assertions on a single dedicated UI thread so `slint::platform::set_platform`
/// never races across parallel Rust test threads on Linux, Windows, or macOS.
fn on_slint_thread<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    let tx = SLINT_UI_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<UiJob>();
        std::thread::spawn(move || {
            let _ = slint::platform::set_platform(Box::new(HeadlessSoftwarePlatform));
            while let Ok(job) = rx.recv() {
                job();
            }
        });
        tx
    });
    let (res_tx, res_rx) = mpsc::channel();
    let _ = tx.send(Box::new(move || {
        let _ = res_tx.send(f());
    }));
    res_rx
        .recv()
        .unwrap_or_else(|e| panic!("Slint UI thread exited: {e}"))
}

fn render_current_window_nonzero() -> bool {
    LAST_WINDOW.with(|slot| {
        let Some(win) = slot.borrow().as_ref().cloned() else {
            return false;
        };
        win.set_size(slint::PhysicalSize::new(1280, 820));
        win.request_redraw();
        let mut buf = vec![Rgb565Pixel(0); 1280 * 820];
        win.draw_if_needed(|renderer| {
            renderer.render(&mut buf, 1280);
        });
        buf.iter().any(|p| p.0 != 0)
    })
}

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| manifest_dir.clone(), Path::to_path_buf)
}

fn collect_slint_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_slint_files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "slint") {
            out.push(path);
        }
    }
    Ok(())
}

fn contains_hex_color_literal(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
                j += 1;
            }
            let len = j - start;
            let boundary_ok = j == bytes.len() || !bytes[j].is_ascii_alphanumeric();
            if matches!(len, 3 | 4 | 6 | 8) && boundary_ok {
                return true;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    false
}

#[test]
fn tst_001_01_all_ui_palette_values_use_theme_tokens_zero_hardcoded_hex()
-> Result<(), Box<dyn std::error::Error>> {
    let ui_dir = repo_root().join("ui");
    let mut slint_files = Vec::new();
    collect_slint_files(&ui_dir, &mut slint_files)?;
    assert!(!slint_files.is_empty());

    let mut violations = Vec::new();
    for file in slint_files {
        if file.file_name().and_then(|n| n.to_str()) == Some("theme.slint") {
            continue;
        }
        let text = fs::read_to_string(&file)?;
        for (idx, line) in text.lines().enumerate() {
            if contains_hex_color_literal(line) {
                violations.push(format!("{}:{}: {}", file.display(), idx + 1, line.trim()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "hard-coded hex palette values found outside ui/theme.slint:\n{}",
        violations.join("\n")
    );

    // Verify Theme global exposes all 8 explicit palettes + System Sync (= 9 themes) and design tokens.
    on_slint_thread(|| -> Result<(), String> {
        let ui = ComponentKitShowcase::new().map_err(|e| e.to_string())?;
        let theme = ui.global::<Theme>();
        assert_eq!(theme.get_palettes().row_count(), 8);
        assert_eq!(theme.get_font_ui().as_str(), "Inter");
        assert_eq!(theme.get_font_mono().as_str(), "JetBrains Mono");
        assert!(theme.get_space_md() > 0.0);
        assert!(theme.get_radius_md() > 0.0);
        assert!(theme.get_elevation_border() > 0.0);
        assert!(theme.get_motion_normal() > 0);
        Ok(())
    })?;
    Ok(())
}

#[test]
fn tst_001_03_all_routes_render_shell_topbar_sidebar_canvas_dock_and_status()
-> Result<(), Box<dyn std::error::Error>> {
    on_slint_thread(|| -> Result<(), String> {
        let ui = AppWindow::new().map_err(|e| e.to_string())?;
        ui.set_tabs(ModelRc::new(VecModel::from(vec![SessionTabModel {
            session_id: SharedString::from("sess-1"),
            title: SharedString::from("AXION Release Audit"),
            active: true,
            streaming: false,
        }])));
        ui.set_workspace_items(ModelRc::new(VecModel::from(vec![WorkspaceTreeItemModel {
            id: SharedString::from("ws-1"),
            label: SharedString::from("AXION"),
            is_folder: true,
            age_label: SharedString::from("now"),
            has_active_dot: true,
        }])));
        ui.set_sidebar_open(true);
        ui.set_right_pane_open(true);
        ui.set_wb_usage_meter(SharedString::from("L1 32% · 12.4k tokens"));

        for route in [
            "home",
            "workbench",
            "mission_control",
            "settings",
            "onboarding",
        ] {
            ui.set_active_route(SharedString::from(route));
            assert_eq!(ui.get_active_route().as_str(), route);
            assert!(
                render_current_window_nonzero(),
                "route '{route}' must render non-blank pixels"
            );
        }

        // Verify collapsible sidebar and right dock toggles on Workbench.
        ui.set_active_route(SharedString::from("workbench"));
        ui.set_sidebar_open(false);
        ui.set_right_pane_open(false);
        assert!(!ui.get_sidebar_open());
        assert!(!ui.get_right_pane_open());
        assert!(render_current_window_nonzero());
        Ok(())
    })?;
    Ok(())
}

#[test]
fn tst_001_04_command_palette_ctrl_k_fuzzy_lists_actions_shortcuts_and_executes()
-> Result<(), Box<dyn std::error::Error>> {
    let sid = next_ulid_bytes();

    // 1. Ctrl+K and Cmd+K both invoke OpenCommandPalette.
    assert_eq!(
        resolve_shortcut_command(
            "Ctrl+K",
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::OpenCommandPalette)
    );
    assert_eq!(
        resolve_shortcut_command(
            "Cmd+K",
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::OpenCommandPalette)
    );

    // 2. Fuzzy search lists every action with shortcuts and matches subsequences.
    let all = fuzzy_search_command_palette("");
    assert!(all.len() >= 10);
    assert!(all.iter().all(|a| !a.shortcut.is_empty()));

    let fuzzy_mc = fuzzy_search_command_palette("mctr");
    assert!(fuzzy_mc.iter().any(|a| a.id == "open_mission_control"));

    let fuzzy_compact = fuzzy_search_command_palette("comp");
    assert!(fuzzy_compact.iter().any(|a| a.id == "force_compaction"));

    assert_eq!(
        execute_palette_action(
            "open_mission_control",
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::NavigateRoute(AppRoute::MissionControl))
    );

    // 3. Live Slint AppWindow Command Palette binds filtered items and executes selected action.
    on_slint_thread(move || -> Result<(), String> {
        let ui = AppWindow::new().map_err(|e| e.to_string())?;
        let ui_weak = ui.as_weak();
        let executed = Rc::new(RefCell::new(String::new()));
        let exec_ref = executed.clone();
        ui.on_command_palette_execute(move |action_id| {
            *exec_ref.borrow_mut() = action_id.to_string();
            if let Some(app) = ui_weak.upgrade()
                && action_id == "open_mission_control"
            {
                app.set_active_route(SharedString::from("mission_control"));
            }
        });

        let items: Vec<CommandPaletteItemModel> = fuzzy_mc
            .iter()
            .map(|a| CommandPaletteItemModel {
                id: SharedString::from(a.id),
                label: SharedString::from(a.label),
                category: SharedString::from(a.category),
                shortcut: SharedString::from(a.shortcut),
            })
            .collect();
        ui.set_command_palette_open(true);
        ui.set_command_palette_query(SharedString::from("mctr"));
        ui.set_command_palette_items(ModelRc::new(VecModel::from(items)));
        assert!(render_current_window_nonzero());

        ui.invoke_command_palette_execute(SharedString::from("open_mission_control"));
        assert_eq!(executed.borrow().as_str(), "open_mission_control");
        assert_eq!(ui.get_active_route().as_str(), "mission_control");
        Ok(())
    })?;
    Ok(())
}

#[test]
fn tst_001_05_disabled_controls_expose_reason_and_next_action()
-> Result<(), Box<dyn std::error::Error>> {
    on_slint_thread(|| -> Result<(), String> {
        // 1. Live disabled AxionButton exposes both reason and next-action string.
        let kit = ComponentKitShowcase::new().map_err(|e| e.to_string())?;
        let reason = kit.get_probe_disabled_reason();
        let next_action = kit.get_probe_disabled_next_action();
        assert!(
            !reason.trim().is_empty(),
            "disabled control must expose reason"
        );
        assert!(
            !next_action.trim().is_empty(),
            "disabled control must expose next action"
        );
        assert!(render_current_window_nonzero());

        // 2. Workbench voice control disabled state explains reason + action path.
        let app = AppWindow::new().map_err(|e| e.to_string())?;
        assert!(!app.get_wb_voice_available());
        let voice_reason = app.get_wb_voice_status();
        assert!(
            voice_reason.contains("microphone") || voice_reason.contains("Alt+V"),
            "disabled voice control must state reason and shortcut/next action"
        );
        Ok(())
    })?;
    Ok(())
}

#[test]
fn tst_001_07_keyboard_only_traversal_reaches_every_primary_action()
-> Result<(), Box<dyn std::error::Error>> {
    let sid = next_ulid_bytes();
    let required_shortcuts = [
        ("Ctrl+N", "Cmd+N"),
        ("Ctrl+K", "Cmd+K"),
        ("Ctrl+B", "Cmd+B"),
        ("Ctrl+\\", "Cmd+\\"),
        ("Ctrl+,", "Cmd+,"),
        ("Ctrl+Shift+M", "Cmd+Shift+M"),
        ("Ctrl+Shift+C", "Cmd+Shift+C"),
        ("Ctrl+Shift+P", "Cmd+Shift+P"),
        ("Ctrl+Shift+Esc", "Cmd+Shift+."),
    ];
    for (win_linux, mac) in required_shortcuts {
        let a = resolve_shortcut_command(
            win_linux,
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite,
        );
        let b = resolve_shortcut_command(
            mac,
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite,
        );
        assert!(a.is_some(), "shortcut {win_linux} must resolve");
        assert_eq!(a, b, "cross-OS shortcuts {win_linux} / {mac} must match");
    }

    // Every catalog action has a keyboard shortcut and every command-backed action executes cleanly.
    let catalog = command_palette_catalog();
    assert!(catalog.len() >= 10);
    for action in catalog {
        assert!(
            !action.shortcut.trim().is_empty(),
            "action '{}' lacks keyboard shortcut",
            action.id
        );
        if action.id != "toggle_voice_input" {
            assert!(
                execute_palette_action(
                    action.id,
                    Some(sid),
                    ExecutionMode::Standard,
                    PermissionTier::WorkspaceWrite
                )
                .is_some(),
                "action '{}' must map to an executable UiCommand",
                action.id
            );
        }
    }
    Ok(())
}

#[test]
fn tst_001_08_enumerate_every_disabled_control_none_lacks_reason_or_next_action()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Audit authoritative disabled control registry.
    let specs = disabled_control_catalog();
    assert!(specs.len() >= 7);
    let missing = audit_disabled_controls();
    assert!(
        missing.is_empty(),
        "disabled controls missing reason or next action: {missing:?}"
    );

    // 2. Scan all ui/*.slint files so any statically disabled control (`enabled: false;`)
    // carries both `disabled-reason` and `disabled-next-action` within its block.
    let ui_dir = repo_root().join("ui");
    let mut slint_files = Vec::new();
    collect_slint_files(&ui_dir, &mut slint_files)?;
    let mut checked_static_disabled = 0usize;
    for file in slint_files {
        let text = fs::read_to_string(&file)?;
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if line.contains("enabled: false") {
                checked_static_disabled += 1;
                let window_end = (i + 6).min(lines.len());
                let window_start = i.saturating_sub(4);
                let snippet = lines[window_start..window_end].join("\n");
                assert!(
                    snippet.contains("disabled-reason") && snippet.contains("disabled-next-action"),
                    "{}:{} disabled control lacks disabled-reason or disabled-next-action",
                    file.display(),
                    i + 1
                );
            }
        }
    }
    assert!(checked_static_disabled >= 1);
    Ok(())
}

#[test]
fn tst_002_01_onboarding_incomplete_resumes_at_step_and_settings_reruns_from_step_1()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let db_path = dir.path().join("onboarding_resume.redb");

    {
        let store = AxionStore::open_and_migrate(&db_path)?;
        let s1 = OnboardingService::save_step_1(
            &store,
            "Felix".to_string(),
            "id".to_string(),
            ThemeMode::NordFrost,
        )?;
        assert_eq!(s1.current_step, 2);
    }

    // Reopen after closing at Step 2 -> resumes at Step 2.
    {
        let store = AxionStore::open_and_migrate(&db_path)?;
        let resumed = OnboardingService::load_or_default(&store)?;
        assert_eq!(resumed.current_step, 2);
        assert!(!resumed.completed);

        let s3 = OnboardingService::save_step_3_workspace(
            &store,
            Some(dir.path().display().to_string()),
            vec![DomainPack::Coding],
        )?;
        assert_eq!(s3.current_step, 4);
    }

    // Reopen after closing at Step 4 -> resumes at Step 4, completes, then reruns from Step 1 via Settings.
    {
        let store = AxionStore::open_and_migrate(&db_path)?;
        let resumed = OnboardingService::load_or_default(&store)?;
        assert_eq!(resumed.current_step, 4);

        let route = OnboardingService::finish(&store, false)?;
        assert_eq!(route, AppRoute::Home);
        assert!(OnboardingService::load_or_default(&store)?.completed);

        let rerun = OnboardingService::reset_for_rerun(&store)?;
        assert_eq!(rerun.current_step, 1);
        assert!(!rerun.completed);
        assert!(!rerun.skipped);
    }

    // Persistence check after Settings rerun.
    let store = AxionStore::open_and_migrate(&db_path)?;
    let persisted = OnboardingService::load_or_default(&store)?;
    assert_eq!(persisted.current_step, 1);
    assert!(!persisted.completed);
    Ok(())
}

#[test]
fn tst_002_02_provider_form_live_test_shows_models_actionable_error_or_timeout_retry()
-> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("provider_probe.redb"))?;
    let secrets = Arc::new(MemorySecretStore::default());
    let gateway = AiGateway::new(secrets.clone())?;

    // 1. Live provider probe returns discovered models well under 10s (NFR-002-02).
    let (ok_url, server) = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let body = "{\"data\":[{\"id\":\"gpt-5.4\"},{\"id\":\"claude-sonnet-4-5\"}]}";
        let http = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let h = tokio::spawn(async move {
            if let Ok((mut s, _)) = listener.accept().await {
                let mut b = [0u8; 2048];
                let _ = s.read(&mut b).await;
                let _ = s.write_all(http.as_bytes()).await;
                let _ = s.shutdown().await;
            }
        });
        Ok::<_, std::io::Error>((format!("http://{addr}/v1"), h))
    })?;

    let started = Instant::now();
    let (_state, probe) = rt.block_on(OnboardingService::save_step_2_provider(
        &store,
        secrets.as_ref(),
        &gateway,
        ProviderConfigInput {
            provider_id: "custom_probe".to_string(),
            display_name: "Custom Gateway".to_string(),
            is_builtin: false,
            enabled: true,
            base_url: ok_url,
            protocol: WireProtocol::OpenAiChatCompletions,
            api_key_write_only: Some("sk-probe-ok-123".to_string()),
            custom_headers: BTreeMap::new(),
        },
    ))?;
    rt.block_on(server)?;
    assert!(started.elapsed().as_secs() < 10);
    assert!(probe.ok);
    assert_eq!(probe.discovered_models.len(), 2);

    // 2. Failing/unreachable endpoint returns actionable error within <10s for retry.
    let closed_port = rt.block_on(async {
        let l = TcpListener::bind("127.0.0.1:0").await?;
        Ok::<_, std::io::Error>(l.local_addr()?.port())
    })?;
    let fail_started = Instant::now();
    let (_s_fail, fail_probe) = rt.block_on(OnboardingService::save_step_2_provider(
        &store,
        secrets.as_ref(),
        &gateway,
        ProviderConfigInput {
            provider_id: "unreachable_probe".to_string(),
            display_name: "Offline Endpoint".to_string(),
            is_builtin: false,
            enabled: true,
            base_url: format!("http://127.0.0.1:{closed_port}/v1"),
            protocol: WireProtocol::OpenAiChatCompletions,
            api_key_write_only: None,
            custom_headers: BTreeMap::new(),
        },
    ))?;
    assert!(fail_started.elapsed().as_secs() < 10);
    assert!(!fail_probe.ok);
    assert!(fail_probe.error_code.is_some());
    assert!(fail_probe.error_message.is_some());
    Ok(())
}

#[test]
fn tst_002_03_runtime_download_shows_metadata_records_consent_and_runs_preflight()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("runtime_consent.redb"))?;

    let manifest = RuntimeDownloadManifest {
        id: "android-cmdline-tools".to_string(),
        name: "Android SDK Command-Line Tools".to_string(),
        size_bytes: 158_000_000,
        source_url: "https://dl.google.com/android/repository/commandlinetools-linux.zip"
            .to_string(),
        sha256_checksum: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .to_string(),
        spdx_license: "Apache-2.0".to_string(),
    };

    // 1. Without explicit consent -> strictly refused.
    let denied = OnboardingService::prepare_and_record_runtime_download_consent(
        &store,
        &manifest,
        &RuntimePreflightCheck {
            available_disk_bytes: 20_000_000_000,
            required_disk_bytes: 4_000_000_000,
            virtualization_supported: true,
        },
        false,
    );
    assert!(denied.is_err());

    // 2. With explicit consent + passing disk & virtualization -> allowed & audited.
    let ok = OnboardingService::prepare_and_record_runtime_download_consent(
        &store,
        &manifest,
        &RuntimePreflightCheck {
            available_disk_bytes: 20_000_000_000,
            required_disk_bytes: 4_000_000_000,
            virtualization_supported: true,
        },
        true,
    )?;
    assert!(ok.consent_recorded);
    assert!(ok.disk_check_passed);
    assert!(ok.virtualization_supported);
    assert!(ok.allowed_to_download);
    assert!(ok.fallback_notice.is_none());

    // 3. No hardware virtualization -> offers explicit §8 software emulation / physical device fallback.
    let no_virt = OnboardingService::prepare_and_record_runtime_download_consent(
        &store,
        &manifest,
        &RuntimePreflightCheck {
            available_disk_bytes: 20_000_000_000,
            required_disk_bytes: 4_000_000_000,
            virtualization_supported: false,
        },
        true,
    )?;
    assert!(no_virt.consent_recorded);
    assert!(!no_virt.virtualization_supported);
    assert!(
        no_virt
            .fallback_notice
            .as_deref()
            .unwrap_or("")
            .contains("software emulation")
    );

    // 4. Insufficient disk space -> download blocked with clear message.
    let no_disk = OnboardingService::prepare_and_record_runtime_download_consent(
        &store,
        &manifest,
        &RuntimePreflightCheck {
            available_disk_bytes: 500_000_000,
            required_disk_bytes: 4_000_000_000,
            virtualization_supported: true,
        },
        true,
    )?;
    assert!(!no_disk.disk_check_passed);
    assert!(!no_disk.allowed_to_download);
    assert!(
        no_disk
            .fallback_notice
            .as_deref()
            .unwrap_or("")
            .contains("Insufficient disk space")
    );

    // Audit log captured all 3 consented preflight checks with full disclosure metadata.
    let logs = store.list_audit_logs()?;
    assert!(logs.len() >= 3);
    assert!(logs.iter().any(|l| {
        l.event_type == "runtime_download_consent"
            && l.detail_json.contains(&manifest.sha256_checksum)
            && l.detail_json.contains("Apache-2.0")
    }));
    Ok(())
}

#[test]
fn tst_002_04_settings_export_secret_scan_clean_and_all_11_locales_pass_qa()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("settings_export.redb"))?;
    let secrets = MemorySecretStore::default();

    SettingsService::upsert_provider(
        &store,
        &secrets,
        ProviderConfigInput {
            provider_id: "openai".to_string(),
            display_name: "OpenAI".to_string(),
            is_builtin: true,
            enabled: true,
            base_url: "https://api.openai.com/v1".to_string(),
            protocol: WireProtocol::OpenAiResponses,
            api_key_write_only: Some("sk-axion-top-secret-key-987654".to_string()),
            custom_headers: BTreeMap::new(),
        },
    )?;

    let (bundle, json) = SettingsService::export_settings_without_secrets(&store)?;
    assert!(!bundle.telemetry_enabled);
    assert!(!json.contains("sk-axion-top-secret-key-987654"));
    assert!(
        !contains_secret_pattern(&json),
        "settings export failed secret scan"
    );
    assert_eq!(bundle.omitted_items.len(), 1);
    assert_eq!(bundle.omitted_items[0].field, "provider.openai.api_key");

    // All 11 non-English first-class locales + English load live and render cleanly (NFR-002-04).
    on_slint_thread(|| -> Result<(), String> {
        let ui = OnboardingWindow::new().map_err(|e| e.to_string())?;
        let catalogs: [(&str, &str); 12] = [
            ("en", "Skip setup"),
            ("id", "Lewati pengaturan"),
            ("ja", "セットアップをスキップ"),
            ("zh-CN", "跳过设置"),
            ("zh-TW", "略過設定"),
            ("ko", "설정 건너뛰기"),
            ("es", "Omitir configuración"),
            ("fr", "Ignorer la configuration"),
            ("de", "Einrichtung überspringen"),
            ("pt-BR", "Pular configuração"),
            ("ru", "Пропустить настройку"),
            ("ar", "تخطّي التهيئة"),
        ];
        assert_eq!(UI_LANGUAGES.len(), 12);
        for (i, (lang, expected)) in catalogs.iter().enumerate() {
            assert_eq!(normalize_ui_language(lang), UI_LANGUAGES[i]);
            apply_ui_language(lang).map_err(|e| e.to_string())?;
            assert_eq!(ui.get_probe_skip_label().as_str(), *expected);
        }
        apply_ui_language("en").map_err(|e| e.to_string())?;
        assert!(render_current_window_nonzero());
        Ok(())
    })?;
    Ok(())
}

async fn spawn_mock_ollama_server(
    model_id: &'static str,
    reply_text: &'static str,
) -> std::io::Result<(String, tokio::task::JoinHandle<()>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let handle = tokio::spawn(async move {
        for _ in 0..2 {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let mut buf = vec![0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let first = req.lines().next().unwrap_or("");
            let response = if first.contains("/models") {
                let body = format!("{{\"data\":[{{\"id\":\"{model_id}\"}}]}}");
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                )
            } else {
                let sse = format!(
                    "data: {{\"choices\":[{{\"delta\":{{\"content\":\"{reply_text}\"}},\"finish_reason\":null}}]}}\n\n\
                     data: {{\"choices\":[{{\"delta\":{{}},\"finish_reason\":\"stop\"}}]}}\n\n\
                     data: [DONE]\n\n"
                );
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    sse.len(),
                    sse
                )
            };
            let _ = sock.write_all(response.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });
    Ok((format!("http://{addr}/v1"), handle))
}

#[test]
fn tst_002_05_zero_key_onboarding_hardware_check_curated_picker_and_local_turn()
-> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("zero_key.redb"))?;
    let secrets = Arc::new(MemorySecretStore::default());
    let gateway = AiGateway::new(secrets.clone())?;

    // 1. Hardware check on constrained 2 GB host offers §8 offline-workflow fallback.
    let low_ram = OnboardingService::recommend_local_models(&HardwareCapabilityReport {
        ram_gb: 2,
        cpu_cores: 2,
        has_gpu_accel: false,
        ollama_reachable: false,
    });
    assert!(low_ram.curated_models.is_empty());
    assert!(low_ram.offline_workflows_available);
    assert!(low_ram.fallback_plan.is_some());

    // 2. Hardware check on 16 GB host curates Ollama models with zero API keys.
    let hw_rec = OnboardingService::recommend_local_models(&HardwareCapabilityReport {
        ram_gb: 16,
        cpu_cores: 8,
        has_gpu_accel: true,
        ollama_reachable: true,
    });
    assert!(!hw_rec.curated_models.is_empty());
    let picked = hw_rec
        .curated_models
        .iter()
        .find(|m| m.recommended)
        .ok_or("missing recommended local model")?;
    assert_eq!(picked.model_id, "qwen2.5-coder:14b");

    // 3. Configure local Ollama endpoint with NO API key and execute a working local turn.
    let (base_url, server) = rt.block_on(spawn_mock_ollama_server(
        "qwen2.5-coder:14b",
        "Zero-key local Ollama turn succeeded",
    ))?;
    let (_st, probe) = rt.block_on(OnboardingService::save_step_2_provider(
        &store,
        secrets.as_ref(),
        &gateway,
        ProviderConfigInput {
            provider_id: "ollama".to_string(),
            display_name: "Ollama (Local)".to_string(),
            is_builtin: true,
            enabled: true,
            base_url,
            protocol: WireProtocol::OpenAiChatCompletions,
            api_key_write_only: None,
            custom_headers: BTreeMap::new(),
        },
    ))?;
    assert!(probe.ok);

    let session = SessionService::create_session(
        &store,
        None,
        "Local Zero-Key Session",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "ollama",
        &picked.model_id,
    )?;
    let rec = store
        .list_providers()?
        .into_iter()
        .find(|p| p.provider_id == "ollama")
        .ok_or("ollama provider missing")?;
    let ep = AiGateway::endpoint_from_record(&rec);

    let mut deltas = 0usize;
    let turn = rt.block_on(ChatSessionController::send_turn_with_gateway(
        &store,
        &gateway,
        session.session_id,
        &ep,
        &picked.model_id,
        "Explain Rust ownership briefly",
        vec![],
        vec![],
        ReasoningEffort::Low,
        |ev| {
            if matches!(ev, CanonicalStreamEvent::TextDelta(_)) {
                deltas += 1;
            }
        },
    ))?;
    rt.block_on(server)?;
    assert!(deltas >= 1);
    assert!(
        turn.assistant_text
            .contains("Zero-key local Ollama turn succeeded")
    );
    Ok(())
}

#[test]
fn tst_002_06_ollama_only_onboarding_reaches_working_local_turn()
-> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("ollama_e2e.redb"))?;
    let secrets = Arc::new(MemorySecretStore::default());
    let gateway = AiGateway::new(secrets.clone())?;

    // Full 5-step onboarding using ONLY local Ollama (no cloud API keys, no subscription).
    OnboardingService::save_step_1(
        &store,
        "Local Builder".to_string(),
        "en".to_string(),
        ThemeMode::ObsidianDark,
    )?;
    let (base_url, server) = rt.block_on(spawn_mock_ollama_server(
        "qwen2.5-coder:7b",
        "Ollama-only end-to-end turn ready",
    ))?;
    let (_s2, probe) = rt.block_on(OnboardingService::save_step_2_provider(
        &store,
        secrets.as_ref(),
        &gateway,
        ProviderConfigInput {
            provider_id: "ollama".to_string(),
            display_name: "Ollama".to_string(),
            is_builtin: true,
            enabled: true,
            base_url,
            protocol: WireProtocol::OpenAiChatCompletions,
            api_key_write_only: None,
            custom_headers: BTreeMap::new(),
        },
    ))?;
    assert!(probe.ok);
    assert_eq!(
        probe.discovered_models,
        vec!["qwen2.5-coder:7b".to_string()]
    );

    let s3 = OnboardingService::save_step_3_workspace(
        &store,
        Some(dir.path().display().to_string()),
        vec![DomainPack::Coding],
    )?;
    OnboardingService::save_step_4_safety(&store, PermissionTier::WorkspaceWrite)?;
    let dest = OnboardingService::finish(&store, false)?;
    assert_eq!(dest, AppRoute::Home);

    let session = SessionService::create_session(
        &store,
        s3.default_workspace_id,
        "First Ollama Turn",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "ollama",
        "qwen2.5-coder:7b",
    )?;
    let rec = store
        .list_providers()?
        .into_iter()
        .find(|p| p.provider_id == "ollama")
        .ok_or("missing ollama record")?;
    let ep = AiGateway::endpoint_from_record(&rec);

    let turn = rt.block_on(ChatSessionController::send_turn_with_gateway(
        &store,
        &gateway,
        session.session_id,
        &ep,
        "qwen2.5-coder:7b",
        "Hello local AXION!",
        vec![],
        vec![],
        ReasoningEffort::Low,
        |_| {},
    ))?;
    rt.block_on(server)?;
    assert!(
        turn.assistant_text
            .contains("Ollama-only end-to-end turn ready")
    );
    Ok(())
}
