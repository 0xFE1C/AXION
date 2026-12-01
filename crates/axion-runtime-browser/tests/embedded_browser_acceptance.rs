//! Feature 010 — Embedded Browser & Web Testing acceptance suite (`TST-010-01`..`TST-010-08`,
//! `AC-010-01`..`AC-010-08`, `NFR-010-01`..`04`, `ADR-0010`, closes Issue `#3`).
//!
//! Runs deterministically across Linux, Windows, and macOS over real RFC 6455 WebSocket TCP
//! loopback with zero external network calls and zero provider account/cookie capture (ADR-0026).

#![allow(clippy::expect_used)]

use axion_core::permissions::{EgressAllowlist, PermissionPolicy};
use axion_runtime_browser::BrowserBackend;
use axion_runtime_browser::compositor::{
    BrowserRgbaFrame, BrowserSurfaceController, DisplayEnvironment,
};
use axion_runtime_browser::devserver::{
    DevServerDetection, WorkspaceReloadWatcher, detect_dev_server_url,
};
use axion_runtime_browser::flows::{
    FlowStep, MemoryFlowVault, RecordedFlow, export_playwright_script, replay_flow,
};
use axion_runtime_browser::manager::{
    BrowserBinarySource, BrowserManager, BrowserManagerConfig, ChromiumInstallConsent,
};
use axion_runtime_browser::responsive::{
    DeviceOrientation, DeviceProfile, ViewportCaptureResult, run_responsive_matrix,
    standard_five_viewports,
};
use axion_runtime_browser::ws_cdp::{
    BrowserControllerRole, CdpBrowserSession, LoopbackCdpConfig, LoopbackCdpMockServer,
    evaluate_screencast_budget,
};
use axion_storage::schema::PermissionTier;
use std::path::PathBuf;

fn local_egress() -> EgressAllowlist {
    EgressAllowlist {
        allowed_domains: vec!["localhost".into(), "127.0.0.1".into()],
        allow_loopback: true,
    }
}

#[tokio::test]
async fn tst_010_01_managed_chromium_consent_and_cdp_dock_streaming() {
    let dir = tempfile::tempdir().expect("tempdir");
    let managed_root = dir.path().join("managed");
    let profiles_root = dir.path().join("profiles");
    std::fs::create_dir_all(&managed_root).expect("mkdir managed");
    let fake_bin = managed_root.join("chrome");
    std::fs::write(&fake_bin, b"synthetic-managed-chromium").expect("write bin");

    let manager = BrowserManager::new(BrowserManagerConfig {
        managed_root,
        profiles_root,
        extra_installed_candidates: vec![],
        search_system_paths: false,
    });

    // Without consent, managed Chromium download/launch MUST be refused (`REQ-010-01`).
    let no_consent = ChromiumInstallConsent::default();
    let err = manager
        .resolve_browser(&no_consent)
        .expect_err("consent required");
    assert_eq!(err.code(), "AXION_ERR_BROWSER_CONSENT_REQUIRED");

    // With consent, managed Chromium resolves as primary CDP backend (`AC-010-01`).
    let consent = ChromiumInstallConsent {
        granted: true,
        granted_at_ms: Some(1_796_150_000_000),
        pinned_channel: "chrome-for-testing-134".into(),
    };
    let resolved = manager.resolve_browser(&consent).expect("resolve managed");
    assert_eq!(resolved.source, BrowserBinarySource::ManagedChromium);
    assert!(!resolved.is_fallback);
    assert!(resolved.status_label.contains("Managed Chromium (CDP"));

    // Compositor defaults to ChromiumCdp primary (`ADR-0010`, Issue #3) and receives frames.
    let mut surface = BrowserSurfaceController::new(DisplayEnvironment::LinuxWayland, false);
    assert_eq!(surface.backend(), BrowserBackend::ChromiumCdp);
    assert!(surface.is_cdp_primary());

    let server = LoopbackCdpMockServer::start(LoopbackCdpConfig::default())
        .await
        .expect("start loopback CDP");
    let profile = manager.workspace_profile_dir(dir.path());
    let mut sess = CdpBrowserSession::connect(
        &server.ws_url,
        profile,
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
        local_egress(),
    )
    .await
    .expect("connect CDP");

    let nav = sess.navigate("http://127.0.0.1:5173").await.expect("nav");
    assert!(nav.untrusted_data);
    surface.set_url(sess.current_url());
    surface.push_osr_frame(BrowserRgbaFrame {
        width: 1280,
        height: 720,
        rgba: vec![0x4B; 1280 * 720 * 4],
    });
    assert_eq!(surface.current_url(), "http://127.0.0.1:5173");
    assert_eq!(surface.latest_osr_frame().map(|f| f.width), Some(1280));
}

#[tokio::test]
async fn tst_010_02_agent_browser_tools_cover_full_cdp_surface_with_permissions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = LoopbackCdpMockServer::start(LoopbackCdpConfig::default())
        .await
        .expect("start CDP");

    let mut sess = CdpBrowserSession::connect(
        &server.ws_url,
        dir.path().join("ws-prof"),
        PermissionPolicy::new(PermissionTier::FullAccessAutonomous),
        local_egress(),
    )
    .await
    .expect("connect CDP");

    // Exercise every tool listed in REQ-010-02 (`AC-010-02`) and verify untrusted_data = true (`NFR-010-04`).
    let nav1 = sess
        .navigate("http://127.0.0.1:5173/home")
        .await
        .expect("nav1");
    let nav2 = sess
        .navigate("http://127.0.0.1:5173/login")
        .await
        .expect("nav2");
    let back = sess.back().await.expect("back");
    let fwd = sess.forward().await.expect("forward");
    let click = sess.click(40.0, 50.0).await.expect("click");
    let typed = sess.type_text("hello").await.expect("type");
    let key = sess.press_key("Enter").await.expect("press_key");
    let hover = sess.hover(10.0, 20.0).await.expect("hover");
    let scroll = sess.scroll(10.0, 20.0, 0.0, 120.0).await.expect("scroll");
    let select = sess.select_option("#plan", "pro").await.expect("select");
    let upload = sess
        .upload_files(42, &["/tmp/demo.txt".into()])
        .await
        .expect("upload");
    let wait = sess.wait_for_selector("#app").await.expect("wait_for");
    let shot = sess.screenshot().await.expect("screenshot");
    let ax = sess.ax_tree_snapshot().await.expect("ax_snapshot");
    let dom = sess.dom_query("button").await.expect("dom_query");
    let tabs = sess.list_tabs().await.expect("tabs");
    let eval = sess.eval_script("1 + 1").await.expect("eval_script");
    let cookies = sess.get_cookies().await.expect("cookies");
    let storage = sess.get_storage().await.expect("storage");

    for out in [
        &nav1, &nav2, &back, &fwd, &click, &typed, &key, &hover, &scroll, &select, &upload, &wait,
        &shot, &ax, &dom, &tabs, &eval, &cookies, &storage,
    ] {
        assert!(
            out.untrusted_data,
            "NFR-010-04: tool '{}' must mark output untrusted",
            out.tool_name
        );
    }
    assert!(ax.data.get("nodes").is_some(), "AX tree must return nodes");
    assert!(
        shot.data.get("data").is_some(),
        "screenshot must return base64 PNG"
    );

    let diag = sess.sync_diagnostics(1000).await;
    assert!(
        !diag.console_errors.is_empty(),
        "console diagnostics must stream via CDP"
    );

    // ReadOnly tier denies mutating script execution (`REQ-010-02` permission gating).
    let mut ro_sess = CdpBrowserSession::connect(
        &server.ws_url,
        dir.path().join("ws-ro"),
        PermissionPolicy::new(PermissionTier::ReadOnly),
        local_egress(),
    )
    .await
    .expect("connect ro");
    let denied = ro_sess
        .eval_script("document.body.innerHTML = 'x'")
        .await
        .expect_err("ReadOnly must deny eval_script");
    assert_eq!(denied.code(), "AXION_ERR_BROWSER_PERMISSION_DENIED");

    // REQ-010-02 §8: unavailable CDP domain labels missing tool while keeping working subset!
    let partial_srv = LoopbackCdpMockServer::start(LoopbackCdpConfig {
        unavailable_methods: vec!["Accessibility.getFullAXTree".into()],
        ..Default::default()
    })
    .await
    .expect("partial CDP");
    let mut partial_sess = CdpBrowserSession::connect(
        &partial_srv.ws_url,
        dir.path().join("ws-partial"),
        PermissionPolicy::new(PermissionTier::FullAccessAutonomous),
        local_egress(),
    )
    .await
    .expect("connect partial");
    let ax_err = partial_sess
        .ax_tree_snapshot()
        .await
        .expect_err("AX domain unavailable");
    assert_eq!(ax_err.code(), "AXION_ERR_BROWSER_CDP_DOMAIN_UNAVAILABLE");
    assert!(
        partial_sess
            .unavailable_tools()
            .contains_key("browser_ax_snapshot")
    );
    // Working subset stays completely usable!
    assert!(partial_sess.screenshot().await.is_ok());
}

#[tokio::test]
async fn tst_010_03_responsive_matrix_captures_five_viewports_and_layout_report() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = LoopbackCdpMockServer::start(LoopbackCdpConfig::default())
        .await
        .expect("start CDP");
    let mut sess = CdpBrowserSession::connect(
        &server.ws_url,
        dir.path().join("ws-resp"),
        PermissionPolicy::new(PermissionTier::FullAccessAutonomous),
        local_egress(),
    )
    .await
    .expect("connect");

    let mut profiles = standard_five_viewports();
    assert_eq!(profiles.len(), 5);
    // Also support custom device profile (`REQ-010-03`).
    profiles.push(DeviceProfile {
        id: "custom-ultrawide".into(),
        label: "Custom (2560x1080)".into(),
        width: 2560,
        height: 1080,
        device_scale_factor: 1.5,
        mobile_touch: false,
        user_agent: "AXION-Custom-UA/1.0".into(),
        orientation: DeviceOrientation::Landscape,
    });

    let out_dir = dir.path().join("matrix_ok");
    let report = run_responsive_matrix(&mut sess, "http://127.0.0.1:5173", &profiles, &out_dir)
        .await
        .expect("run matrix");
    assert_eq!(report.captured_count, 6);
    assert_eq!(report.skipped_count, 0);
    assert!(
        report.total_issues >= 2,
        "expected mobile-375 overflow + small touch target layout issues"
    );
    assert!(report.untrusted_data);
    for r in &report.results {
        if let ViewportCaptureResult::Captured {
            screenshot_path, ..
        } = r
        {
            assert!(screenshot_path.is_file(), "PNG must exist on disk");
        }
    }

    // REQ-010-03 §8: if one profile fails capture, mark it Skipped and keep all others!
    let flaky_srv = LoopbackCdpMockServer::start(LoopbackCdpConfig {
        fail_screenshot_widths: vec![768],
        ..Default::default()
    })
    .await
    .expect("flaky CDP");
    let mut flaky_sess = CdpBrowserSession::connect(
        &flaky_srv.ws_url,
        dir.path().join("ws-flaky"),
        PermissionPolicy::new(PermissionTier::FullAccessAutonomous),
        local_egress(),
    )
    .await
    .expect("connect flaky");
    let partial = run_responsive_matrix(
        &mut flaky_sess,
        "http://127.0.0.1:5173",
        &standard_five_viewports(),
        &dir.path().join("matrix_partial"),
    )
    .await
    .expect("partial matrix");
    assert_eq!(partial.captured_count, 4);
    assert_eq!(partial.skipped_count, 1);
    assert!(partial.results.iter().any(|r| matches!(
        r,
        ViewportCaptureResult::Skipped { profile_id, reason, .. }
            if profile_id == "tablet-768" && reason.contains("768")
    )));
}

#[tokio::test]
async fn tst_010_04_flow_record_replay_export_and_blind_vault_credentials() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = LoopbackCdpMockServer::start(LoopbackCdpConfig::default())
        .await
        .expect("start CDP");
    let mut sess = CdpBrowserSession::connect(
        &server.ws_url,
        dir.path().join("ws-flow"),
        PermissionPolicy::new(PermissionTier::FullAccessAutonomous),
        local_egress(),
    )
    .await
    .expect("connect");

    let secret_plaintext = "SuperSecretStagingPass!987654";
    let mut vault = MemoryFlowVault::default();
    vault.insert("staging_demo_pass", secret_plaintext);

    let flow = RecordedFlow {
        flow_id: "flow-login-001".into(),
        name: "Demo App Login Flow".into(),
        steps: vec![
            FlowStep::Navigate {
                url: "http://127.0.0.1:5173/login".into(),
            },
            FlowStep::Fill {
                selector: "#email".into(),
                value: "demo@example.local".into(),
            },
            FlowStep::FillSecretRef {
                selector: "#password".into(),
                secret_ref_name: "staging_demo_pass".into(),
            },
            FlowStep::Click {
                selector: "#submit-login".into(),
            },
            FlowStep::WaitFor {
                selector: "#dashboard".into(),
                retries: 2,
            },
            FlowStep::AssertText {
                selector: "#welcome-banner".into(),
                expected_substring: "Welcome back, Demo User".into(),
            },
        ],
    };

    let report = replay_flow(&mut sess, &flow, &vault)
        .await
        .expect("replay flow");
    assert!(
        report.passed,
        "recorded login flow must pass: {:?}",
        report.trace
    );
    assert!(report.untrusted_data);

    // Agent NEVER sees secret value in replay report/trace or exported script (`AC-010-04`)!
    let report_json = serde_json::to_string(&report).expect("serialize report");
    assert!(
        !report_json.contains(secret_plaintext),
        "blind vault violated: plaintext password leaked in replay report!"
    );

    let script = export_playwright_script(&flow);
    assert!(script.contains("process.env.AXION_TEST_SECRET_STAGING_DEMO_PASS"));
    assert!(
        !script.contains(secret_plaintext),
        "blind vault violated: plaintext password leaked in exported Playwright script!"
    );
}

#[tokio::test]
async fn tst_010_05_safety_isolation_ai_indicator_and_instant_user_takeover() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ws_a = dir.path().join("workspace-alpha");
    let ws_b = dir.path().join("workspace-beta");
    std::fs::create_dir_all(&ws_a).expect("ws_a");
    std::fs::create_dir_all(&ws_b).expect("ws_b");

    let manager = BrowserManager::new(BrowserManagerConfig {
        managed_root: dir.path().join("managed"),
        profiles_root: dir.path().join("profiles"),
        extra_installed_candidates: vec![],
        search_system_paths: false,
    });
    let prof_a = manager.workspace_profile_dir(&ws_a);
    let prof_b = manager.workspace_profile_dir(&ws_b);
    assert_ne!(
        prof_a, prof_b,
        "NFR-010-03: each workspace must receive a distinct isolated browser profile"
    );

    let server = LoopbackCdpMockServer::start(LoopbackCdpConfig::default())
        .await
        .expect("start CDP");
    let mut sess = CdpBrowserSession::connect(
        &server.ws_url,
        prof_a.clone(),
        PermissionPolicy::new(PermissionTier::FullAccessAutonomous),
        local_egress(),
    )
    .await
    .expect("connect");

    assert_eq!(sess.workspace_profile_dir(), &prof_a);
    assert_eq!(sess.controller(), BrowserControllerRole::Agent);
    assert!(
        sess.ai_controlling_indicator()
            .is_some_and(|s| s.contains("AI is controlling"))
    );

    // Domain rules block unauthorized external domain (`REQ-010-05`).
    let blocked = sess
        .navigate("https://disallowed-external.example/phish")
        .await
        .expect_err("external domain must be blocked");
    assert_eq!(blocked.code(), "AXION_ERR_BROWSER_PERMISSION_DENIED");

    // User clicks inside viewport -> instant takeover blocks agent immediately (`AC-010-05`).
    sess.user_click_takeover();
    assert_eq!(sess.controller(), BrowserControllerRole::User);
    assert!(sess.ai_controlling_indicator().is_none());
    let agent_blocked = sess
        .click(50.0, 50.0)
        .await
        .expect_err("agent actions must stop immediately on user takeover");
    assert_eq!(agent_blocked.code(), "AXION_ERR_BROWSER_PERMISSION_DENIED");

    // REQ-010-05 §8 fallback: stop agent control and hand over fresh tab.
    sess.grant_agent_control();
    let fresh_tab = sess
        .force_stop_agent_and_open_fresh_tab()
        .await
        .expect("handover fresh tab");
    assert_eq!(sess.controller(), BrowserControllerRole::User);
    assert!(!fresh_tab.is_empty());
    assert_eq!(sess.current_url(), "about:blank");
}

#[tokio::test]
async fn tst_010_06_screencast_720p_24fps_and_input_latency_under_100ms() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = LoopbackCdpMockServer::start(LoopbackCdpConfig {
        screencast_frame_count: 30,
        ..Default::default()
    })
    .await
    .expect("start CDP");
    let mut sess = CdpBrowserSession::connect(
        &server.ws_url,
        dir.path().join("ws-stream"),
        PermissionPolicy::new(PermissionTier::FullAccessAutonomous),
        local_egress(),
    )
    .await
    .expect("connect");

    let metrics = sess
        .run_screencast_benchmark(1280, 720, 30)
        .await
        .expect("screencast benchmark");
    assert_eq!(metrics.frames_received, 30);
    assert!(
        metrics.measured_fps >= 24.0,
        "NFR-010-01: expected >= 24 fps at 720p, got {:.1}",
        metrics.measured_fps
    );
    assert!(
        metrics.p95_input_latency_ms < 100.0,
        "NFR-010-02: expected < 100 ms input latency, got {:.2} ms",
        metrics.p95_input_latency_ms
    );
    assert!(metrics.budget_ok);
    assert!(metrics.downgraded_resolution.is_none());

    // REQ-010-06 §8 fallback: missed budget steps down resolution, warns, and links issue!
    let degraded = evaluate_screencast_budget(1280, 720, 10, 1_000, vec![120.0, 135.0]);
    assert!(!degraded.budget_ok);
    assert_eq!(degraded.downgraded_resolution, Some((854, 480)));
    assert!(
        degraded
            .performance_warning
            .as_deref()
            .is_some_and(|w| w.contains("854x480") && w.contains("issues"))
    );
}

#[tokio::test]
async fn tst_010_07_devserver_url_detection_opens_and_refreshes_on_change() {
    let vite_log = "\x1b[32m  VITE v6.1.0\x1b[0m  ready in 210 ms\n  ➜  Local:   \x1b[36mhttp://localhost:5173/\x1b[0m\n";
    let det = detect_dev_server_url(vite_log);
    let detected_url = match det {
        DevServerDetection::Detected {
            url,
            framework_hint,
        } => {
            assert_eq!(framework_hint, "vite");
            assert_eq!(url, "http://localhost:5173/");
            url
        }
        other => panic!("expected Detected URL, got {other:?}"),
    };

    // REQ-010-07 §8 fallback: no URL detected -> manual URL entry + Refresh fallback.
    let no_url = detect_dev_server_url("Compiling project...\nFinished build.");
    assert!(matches!(no_url, DevServerDetection::ManualFallback { .. }));

    // Open detected URL in CDP session and verify file-change triggers automatic Page.reload!
    let dir = tempfile::tempdir().expect("tempdir");
    let page_file = dir.path().join("index.html");
    std::fs::write(&page_file, "<h1>Before change</h1>").expect("write v1");

    let server = LoopbackCdpMockServer::start(LoopbackCdpConfig::default())
        .await
        .expect("start CDP");
    let mut sess = CdpBrowserSession::connect(
        &server.ws_url,
        dir.path().join("ws-dev"),
        PermissionPolicy::new(PermissionTier::FullAccessAutonomous),
        local_egress(),
    )
    .await
    .expect("connect");
    let _ = sess.navigate(&detected_url).await.expect("open dev url");

    let mut watcher = WorkspaceReloadWatcher::watch_files(std::slice::from_ref(&page_file))
        .expect("init watcher");
    assert!(
        watcher
            .poll_and_refresh_if_changed(&mut sess)
            .await
            .expect("poll unchanged")
            .is_empty()
    );

    std::fs::write(&page_file, "<h1>After live edit</h1>").expect("write v2");
    let changed = watcher
        .poll_and_refresh_if_changed(&mut sess)
        .await
        .expect("poll changed");
    assert_eq!(changed, vec![page_file]);

    let reload_eval = sess
        .eval_script("AXION_RELOAD_COUNT")
        .await
        .expect("check reload count");
    assert_eq!(
        reload_eval.data["result"]["value"].as_u64(),
        Some(1),
        "file change must trigger CDP Page.reload"
    );
}

#[test]
fn tst_010_08_installed_browser_fallback_and_missing_browser_guidance() {
    let dir = tempfile::tempdir().expect("tempdir");
    let installed_chrome = dir.path().join("google-chrome");
    std::fs::write(&installed_chrome, b"synthetic-installed-chrome").expect("write chrome");

    // Managed Chromium absent -> automatically falls back to installed Chrome labeled as fallback (`AC-010-08`).
    let mgr_fallback = BrowserManager::new(BrowserManagerConfig {
        managed_root: dir.path().join("missing-managed"),
        profiles_root: dir.path().join("profiles"),
        extra_installed_candidates: vec![(
            BrowserBinarySource::InstalledChrome,
            installed_chrome.clone(),
        )],
        search_system_paths: false,
    });
    let resolved = mgr_fallback
        .resolve_browser(&ChromiumInstallConsent::default())
        .expect("fallback to installed Chrome");
    assert_eq!(resolved.source, BrowserBinarySource::InstalledChrome);
    assert!(resolved.is_fallback);
    assert!(resolved.status_label.contains("Fallback: Installed Chrome"));

    // REQ-010-08 §8: no browser exists at all -> install guidance + issue link (zero dead end).
    let mgr_empty = BrowserManager::new(BrowserManagerConfig {
        managed_root: dir.path().join("missing-managed"),
        profiles_root: dir.path().join("profiles"),
        extra_installed_candidates: vec![(
            BrowserBinarySource::InstalledEdge,
            PathBuf::from("/nonexistent/axion-edge-missing"),
        )],
        search_system_paths: false,
    });
    let err = mgr_empty
        .resolve_browser(&ChromiumInstallConsent::default())
        .expect_err("no browser available");
    assert_eq!(err.code(), "AXION_ERR_BROWSER_UNAVAILABLE");
    assert!(err.to_string().contains("install") || err.to_string().contains("Install"));
    assert!(err.to_string().contains("issues"));
}
