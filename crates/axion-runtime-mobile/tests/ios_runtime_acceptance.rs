//! Feature 012 (`012-ios-runtime`) Integration Acceptance Suite (`TST-012-01`..`TST-012-05`,
//! `AC-012-01`..`AC-012-05`, `REQ-012-01`..`05`, `NFR-012-01`..`04`, `ADR-0013`, closes Issue `#5`).

#![allow(clippy::expect_used)]

use axion_core::PermissionTier;
use axion_core::permissions::PermissionPolicy;
use axion_runtime_mobile::ios::{
    ExpoSimulatorCloudAdapter, HostOs, IosBridgeTransport, RemoteMacBridgeConfig,
    start_cloud_ios_session, start_verified_cloud_ios_session,
};
use axion_runtime_mobile::ios_bridge::{
    LoopbackCloudMcpServer, LoopbackRemoteMacBridgeServer, NonMacIosPathKind,
    build_ssh_tunnel_command, plan_non_macos_ios_paths,
};
use axion_runtime_mobile::ios_runtime::{
    BUNDLES_AXE_GPL, IosDeviceSession, IosInputTransport, IosSessionRoute, IosSimulatorState,
    IosToolOutcome, IosTransportKind, SHIPS_APPLE_BINARIES, XcodeProbeSnapshot,
    evaluate_xcode_probe, select_ios_input_transport,
};
use axion_storage::AxionStore;
use serde_json::json;
use tempfile::tempdir;

#[tokio::test]
async fn tst_012_01_macos_xcode_detection_and_full_simctl_lifecycle_and_operations() {
    let dir = tempdir().expect("tempdir");

    // 1. macOS with Xcode + CLT + accepted license + idb_companion ready (`REQ-012-01`).
    let report = evaluate_xcode_probe(&XcodeProbeSnapshot {
        host_os: HostOs::MacOs,
        developer_dir: Some("/Applications/Xcode.app/Contents/Developer".into()),
        xcodebuild_version_out: Some("Xcode 16.2\nBuild version 16C5032a\n".into()),
        license_accepted: true,
        simctl_ok: true,
        idb_cli_ok: true,
        idb_companion_ok: true,
    });
    assert!(report.clt_installed);
    assert!(report.license_accepted);
    assert!(report.simctl_ready);
    assert!(report.idb_companion_ready);
    assert_eq!(report.xcode_version.as_deref(), Some("Xcode 16.2"));
    assert!(report.guidance.is_none());

    // Verify `idb_companion_ready` requires BOTH `idb` CLI AND `idb_companion` (fixes R08 §4 gap).
    let cli_only = evaluate_xcode_probe(&XcodeProbeSnapshot {
        host_os: HostOs::MacOs,
        developer_dir: Some("/Applications/Xcode.app/Contents/Developer".into()),
        xcodebuild_version_out: Some("Xcode 16.2\n".into()),
        license_accepted: true,
        simctl_ok: true,
        idb_cli_ok: true,
        idb_companion_ok: false,
    });
    assert!(!cli_only.idb_companion_ready);

    // 2. Exercise full `simctl` lifecycle: list, boot, install, launch, openurl, location, push,
    //    screenshot, record_video, and shutdown (`AC-012-01`, `NFR-012-03`).
    let sim_udid = "A1B2C3D4-16PRO-SIM";
    let bridge = LoopbackRemoteMacBridgeServer::start(sim_udid, "iPhone 16 Pro")
        .await
        .expect("start bridge");
    let mut sess = IosDeviceSession::new(
        IosTransportKind::RemoteBridge(bridge.client()),
        IosSessionRoute::LocalMacSimctl,
        select_ios_input_transport(true),
        sim_udid,
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );

    let before_list = sess.list_simulators().await.expect("list before");
    assert_eq!(before_list.len(), 1);
    assert_eq!(before_list[0].state, IosSimulatorState::Shutdown);

    assert!(matches!(
        sess.boot().await.expect("boot"),
        IosToolOutcome::Executed(_)
    ));
    let booted_list = sess.list_simulators().await.expect("list booted");
    assert_eq!(booted_list[0].state, IosSimulatorState::Booted);

    let app_path = dir.path().join("Demo.app");
    std::fs::create_dir_all(&app_path).expect("app bundle dir");
    assert!(matches!(
        sess.install_app(&app_path).await.expect("install"),
        IosToolOutcome::Executed(_)
    ));
    assert!(matches!(
        sess.launch_app("com.axion.iosdemo").await.expect("launch"),
        IosToolOutcome::Executed(_)
    ));
    assert!(matches!(
        sess.open_url("axion://checkout/42").await.expect("openurl"),
        IosToolOutcome::Executed(_)
    ));
    assert!(matches!(
        sess.set_location(37.3349, -122.0090)
            .await
            .expect("location"),
        IosToolOutcome::Executed(_)
    ));
    assert!(matches!(
        sess.simulate_push(
            "com.axion.iosdemo",
            json!({"aps": {"alert": "Order shipped"}})
        )
        .await
        .expect("push"),
        IosToolOutcome::Executed(_)
    ));
    let (png, shot_out) = sess.screenshot().await.expect("screenshot");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(matches!(shot_out, IosToolOutcome::Executed(_)));

    let video_path = dir.path().join("sim.mp4");
    assert!(matches!(
        sess.record_video(3, &video_path).await.expect("video"),
        IosToolOutcome::Executed(_)
    ));
    assert!(video_path.exists());

    assert!(matches!(
        sess.shutdown().await.expect("shutdown"),
        IosToolOutcome::Executed(_)
    ));
    let final_list = sess.list_simulators().await.expect("list final");
    assert_eq!(final_list[0].state, IosSimulatorState::Shutdown);

    let st = bridge.simulator_state(sim_udid).await.expect("sim state");
    assert_eq!(st.active_bundle_id.as_deref(), Some("com.axion.iosdemo"));
    assert_eq!(st.opened_urls, vec!["axion://checkout/42"]);
    assert_eq!(st.location, Some((37.3349, -122.0090)));
    assert_eq!(st.push_count, 1);
    bridge.stop();
}

#[tokio::test]
async fn tst_012_02_simulator_view_frame_render_and_input_injection_with_simctl_fallback() {
    // Primary input transport (`IdbCompanion`) vs fallback (`SimctlScreenshotFallback` + warning, `REQ-012-02` §8).
    let primary = select_ios_input_transport(true);
    assert_eq!(primary.transport, IosInputTransport::IdbCompanion);
    assert!(primary.warning.is_none());

    let fallback = select_ios_input_transport(false);
    assert_eq!(
        fallback.transport,
        IosInputTransport::SimctlScreenshotFallback
    );
    assert!(
        fallback
            .warning
            .as_deref()
            .is_some_and(|w| w.contains("screenshot polling"))
    );

    // Boot simulator, render 360x640 RGBA dock frame, inject tap & text input (`AC-012-02`).
    let bridge = LoopbackRemoteMacBridgeServer::start("SIM-VIEW-01", "iPhone 16")
        .await
        .expect("bridge");
    let mut sess = IosDeviceSession::new(
        IosTransportKind::RemoteBridge(bridge.client()),
        IosSessionRoute::LocalMacSimctl,
        primary,
        "SIM-VIEW-01",
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );
    let _ = sess.boot().await.expect("boot");

    let frame = sess.capture_dock_frame().await.expect("dock frame");
    assert_eq!(frame.width, 360);
    assert_eq!(frame.height, 640);
    assert_eq!(frame.rgba.len(), (360 * 640 * 4) as usize);

    assert!(matches!(
        sess.tap(180.0, 410.0).await.expect("tap"),
        IosToolOutcome::Executed(_)
    ));
    assert!(matches!(
        sess.type_text("hello_ios").await.expect("type"),
        IosToolOutcome::Executed(_)
    ));
    let st = bridge.simulator_state("SIM-VIEW-01").await.expect("state");
    assert_eq!(st.tap_count, 1);
    assert_eq!(st.last_typed.as_deref(), Some("hello_ios"));
    bridge.stop();
}

#[tokio::test]
async fn tst_012_03_android_parity_ios_agent_tools_and_closest_simctl_gap_labeling() {
    let bridge = LoopbackRemoteMacBridgeServer::start("SIM-TOOLS-01", "iPhone 16 Pro")
        .await
        .expect("bridge");
    let mut sess = IosDeviceSession::new(
        IosTransportKind::RemoteBridge(bridge.client()),
        IosSessionRoute::LocalMacSimctl,
        select_ios_input_transport(true),
        "SIM-TOOLS-01",
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );
    let _ = sess.boot().await.expect("boot");

    // Invoke all 6 Android-parity iOS tools (`REQ-012-03`): tap, swipe, type, screenshot, ui_hierarchy, logs.
    let outputs = vec![
        sess.tap(195.0, 420.0).await.expect("tap"),
        sess.swipe(180.0, 500.0, 180.0, 120.0, 220)
            .await
            .expect("swipe"),
        sess.type_text("axion").await.expect("type"),
        sess.screenshot().await.expect("screenshot").1,
        sess.ui_hierarchy().await.expect("ui_hierarchy"),
        sess.logs(Some("com.axion.iosdemo")).await.expect("logs"),
    ];
    for out in outputs {
        match out {
            IosToolOutcome::Executed(v) => {
                assert_eq!(
                    v["untrusted_data"], true,
                    "iOS tool output must be untrusted: {v}"
                );
                assert_eq!(v["within_s05_budget"], true);
            }
            other => panic!("expected Executed, got {other:?}"),
        }
    }

    // ReadOnly policy denies mutations (`Constitution Art. III.2`).
    let mut ro_sess = IosDeviceSession::new(
        IosTransportKind::RemoteBridge(bridge.client()),
        IosSessionRoute::LocalMacSimctl,
        select_ios_input_transport(true),
        "SIM-TOOLS-01",
        PermissionPolicy::new(PermissionTier::ReadOnly),
    );
    assert!(ro_sess.tap(10.0, 10.0).await.is_err());

    // Unavailable tool names closest `xcrun simctl` equivalent (`REQ-012-03` §8, `AC-012-03`).
    sess.mark_tool_unavailable("ui_hierarchy");
    match sess.ui_hierarchy().await.expect("fallback") {
        IosToolOutcome::ClosestSimctlEquivalent {
            requested_tool,
            reason,
            closest_simctl_command,
        } => {
            assert_eq!(requested_tool, "ui_hierarchy");
            assert!(reason.contains("unavailable"));
            assert!(closest_simctl_command.contains("xcrun simctl"));
        }
        other => panic!("expected ClosestSimctlEquivalent, got {other:?}"),
    }

    bridge.stop();
}

#[tokio::test]
async fn tst_012_04_windows_linux_three_shipped_paths_cloud_mcp_and_quota_handling() {
    // 1. Both Windows & Linux ALWAYS expose all three working paths (`REQ-012-04`, `AC-012-04`).
    for os in [HostOs::Windows, HostOs::Linux] {
        let plan = plan_non_macos_ios_paths(os, false, false);
        assert_eq!(plan.paths.len(), 3);
        assert!(
            plan.paths
                .iter()
                .any(|p| p.kind == NonMacIosPathKind::RemoteMacSsh)
        );
        assert!(
            plan.paths
                .iter()
                .any(|p| p.kind == NonMacIosPathKind::CloudDeviceMcp)
        );
        assert!(plan.paths.iter().any(|p| {
            p.kind == NonMacIosPathKind::CrossPlatformAndroidWeb
                && !p.requires_local_apple_hardware
                && p.ready_now
        }));
        // When SSH & cloud are unconfigured, cross-platform Android/web remains ready (`REQ-012-04` §8).
        assert_eq!(
            plan.recommended_immediate_path,
            NonMacIosPathKind::CrossPlatformAndroidWeb
        );
    }

    // 2. SSH local port-forwarding command uses BatchMode and never embeds raw secrets.
    let cfg = RemoteMacBridgeConfig {
        bridge_id: "win-to-mac".into(),
        host: "10.0.0.25".into(),
        port: 7443,
        transport: IosBridgeTransport::SshTunnel,
        secret_ref: "keychain:axion.ios.ssh.win-to-mac".into(),
    };
    let ssh_cmd = build_ssh_tunnel_command(&cfg, "dev", 17443);
    assert_eq!(ssh_cmd[0], "ssh");
    assert!(
        ssh_cmd
            .iter()
            .any(|a| a == "127.0.0.1:17443:127.0.0.1:7443")
    );
    assert!(!ssh_cmd.iter().any(|a| a.contains("keychain:")));

    // 3. Fabricated cloud adapter is gone (closes Issue #5); real Cloud MCP succeeds & quota error is honest.
    let dir = tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("cloud.redb")).expect("store");
    assert!(
        start_cloud_ios_session(
            &store,
            &ExpoSimulatorCloudAdapter,
            "/tmp/app.tar.gz",
            "iPhone-16"
        )
        .is_err()
    );

    let live_mcp = LoopbackCloudMcpServer::start(false)
        .await
        .expect("live mcp");
    let rec = start_verified_cloud_ios_session(
        &store,
        &live_mcp.client(),
        "/tmp/app.tar.gz",
        "iPhone-16-Pro",
    )
    .await
    .expect("verified mcp session");
    assert_eq!(rec.device_id, "cloud-ios-mcp:mcp-cloud-session-live-01");

    // Same `IosDeviceSession` API drives Cloud MCP too (`NFR-012-04`).
    let mut cloud_sess = IosDeviceSession::new(
        IosTransportKind::CloudMcp(live_mcp.client()),
        IosSessionRoute::CloudDeviceMcp {
            endpoint: live_mcp.addr().to_string(),
        },
        select_ios_input_transport(true),
        "cloud-sim-1",
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );
    assert!(matches!(
        cloud_sess.tap(100.0, 200.0).await.expect("cloud tap"),
        IosToolOutcome::Executed(_)
    ));
    live_mcp.stop();

    // Edge case: cloud quota exhausted returns clear actionable error (§7).
    let quota_mcp = LoopbackCloudMcpServer::start(true)
        .await
        .expect("quota mcp");
    let err = start_verified_cloud_ios_session(
        &store,
        &quota_mcp.client(),
        "/tmp/app.tar.gz",
        "iPhone-16-Pro",
    )
    .await
    .expect_err("expected quota error");
    assert!(err.to_string().contains("quota exhausted"));
    quota_mcp.stop();
}

#[test]
fn tst_012_05_missing_xcode_and_unaccepted_license_guide_user_with_zero_apple_binaries() {
    const {
        assert!(!SHIPS_APPLE_BINARIES);
        assert!(!BUNDLES_AXE_GPL);
    }

    // Missing Xcode on macOS -> user-initiated guidance + remote/cloud alternatives (`REQ-012-05`).
    let missing = evaluate_xcode_probe(&XcodeProbeSnapshot {
        host_os: HostOs::MacOs,
        developer_dir: None,
        xcodebuild_version_out: None,
        license_accepted: false,
        simctl_ok: false,
        idb_cli_ok: false,
        idb_companion_ok: false,
    });
    assert!(!missing.simctl_ready);
    let g = missing.guidance.expect("missing Xcode guidance");
    assert!(!g.ships_apple_binaries);
    assert!(g.steps.iter().any(|s| s.contains("Mac App Store")));
    assert!(g.alternative_paths.iter().any(|p| p == "cloud_device_mcp"));

    // Installed Xcode with unaccepted license (§7 edge case).
    let unlicensed = evaluate_xcode_probe(&XcodeProbeSnapshot {
        host_os: HostOs::MacOs,
        developer_dir: Some("/Applications/Xcode.app/Contents/Developer".into()),
        xcodebuild_version_out: Some("Xcode 16.2\n".into()),
        license_accepted: false,
        simctl_ok: true,
        idb_cli_ok: false,
        idb_companion_ok: false,
    });
    assert!(!unlicensed.simctl_ready);
    let lg = unlicensed.guidance.expect("license guidance");
    assert!(!lg.ships_apple_binaries);
    assert!(
        lg.steps
            .iter()
            .any(|s| s.contains("xcodebuild -license accept"))
    );
}
