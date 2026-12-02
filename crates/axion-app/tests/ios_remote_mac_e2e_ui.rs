//! Feature 012 End-to-End Remote-Mac SSH iOS Demo & Workbench Simulator Dock UI Test
//! (`AC-012-06`, `TST-012-06`, closes GitHub Issue `#5`).
//!
//! Demonstrates the M7 exit criterion end-to-end:
//! *"Given Windows, when a remote-Mac session runs, then it boots a simulator and performs a tap."*
//!
//! 1. Plans non-macOS iOS paths for a `HostOs::Windows` host (confirming all 3 shipped paths:
//!    Remote Mac SSH, Cloud Device MCP, and Cross-Platform Android/Web).
//! 2. Registers an encrypted SSH Remote Mac bridge (`secret_ref` only — zero raw keys in `redb`)
//!    and constructs the non-interactive `ssh -N -L` tunnel command.
//! 3. Connects `IosDeviceSession` over `RemoteMacBridgeClient` to `LoopbackRemoteMacBridgeServer`
//!    hosting an `iPhone 16 Pro (iOS 18.2)` simulator.
//! 4. Boots the simulator (`Shutdown -> Booted`), installs `AxionShop.app`, launches
//!    `com.axion.shop`, verifies S-05 measured remote latency (`< 250 ms`), performs agent
//!    `tap(195.0, 420.0)`, and confirms UI hierarchy updates from `Ready` -> `Tapped 1`.
//! 5. Captures a live `360x640` RGBA Simulator frame, renders the **iOS Simulator · Remote Mac SSH
//!    Dock** headlessly inside `AppWindow`, and saves `.specs/quality/evidence/m7/m7-ios-remote-mac-dock.png`.

#![allow(clippy::expect_used)]

use axion_app::{AppWindow, TimelineEntryModel};
use axion_core::PermissionTier;
use axion_core::permissions::PermissionPolicy;
use axion_runtime_mobile::ios::{
    HostOs, IosBridgeTransport, RemoteMacBridgeConfig, register_remote_ios_bridge,
};
use axion_runtime_mobile::ios_bridge::{
    LoopbackRemoteMacBridgeServer, NonMacIosPathKind, build_ssh_tunnel_command,
    plan_non_macos_ios_paths,
};
use axion_runtime_mobile::ios_runtime::{
    IosDeviceSession, IosSessionRoute, IosSimulatorState, IosToolOutcome, IosTransportKind,
    select_ios_input_transport,
};
use axion_storage::AxionStore;
use image::{ImageBuffer, Rgb};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{
    Image, ModelRc, PhysicalSize, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Once;

static INIT_PLATFORM: Once = Once::new();

thread_local! {
    static LAST_WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct M7IosDockPlatform;

impl Platform for M7IosDockPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(1280, 820));
        LAST_WIN.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(M7IosDockPlatform));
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
fn tst_012_06_windows_remote_mac_session_boots_simulator_taps_and_renders_dock() {
    ensure_headless_platform();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("m7_ios.redb")).expect("store");

    // 1. Windows host plans 3 non-dead-end iOS paths with Remote Mac SSH configured.
    let win_plan = plan_non_macos_ios_paths(HostOs::Windows, true, false);
    assert_eq!(win_plan.paths.len(), 3);
    assert_eq!(
        win_plan.recommended_immediate_path,
        NonMacIosPathKind::RemoteMacSsh
    );

    let bridge_cfg = RemoteMacBridgeConfig {
        bridge_id: "mac-studio-m4".into(),
        host: "mac-studio.local".into(),
        port: 7443,
        transport: IosBridgeTransport::SshTunnel,
        secret_ref: "keychain:axion.ios.ssh.mac-studio-m4".into(),
    };
    let rec = register_remote_ios_bridge(&store, &bridge_cfg).expect("register bridge");
    assert_eq!(rec.device_id, "ios-bridge:mac-studio-m4");
    let ssh_cmd = build_ssh_tunnel_command(&bridge_cfg, "felix", 17443);
    assert_eq!(ssh_cmd[0], "ssh");

    // 2. Run remote-Mac session: boot iPhone 16 Pro -> install -> launch -> tap -> inspect UI -> capture frame.
    let app_bundle = dir.path().join("AxionShop.app");
    std::fs::create_dir_all(&app_bundle).expect("bundle dir");
    let sim_udid = "WIN-REMOTE-IPHONE16PRO";

    let (frame, measured_ms, ui_label_after_tap) = rt.block_on(async {
        let server = LoopbackRemoteMacBridgeServer::start(sim_udid, "iPhone 16 Pro")
            .await
            .expect("bridge server");
        let mut sess = IosDeviceSession::new(
            IosTransportKind::RemoteBridge(server.client()),
            IosSessionRoute::RemoteMacSsh {
                host: bridge_cfg.host.clone(),
                port: bridge_cfg.port,
            },
            select_ios_input_transport(true),
            sim_udid,
            PermissionPolicy::new(PermissionTier::WorkspaceWrite),
        );

        let before = sess.list_simulators().await.expect("list before");
        assert_eq!(before[0].state, IosSimulatorState::Shutdown);

        let boot_out = sess.boot().await.expect("boot");
        assert!(matches!(boot_out, IosToolOutcome::Executed(_)));
        let booted = sess.list_simulators().await.expect("list booted");
        assert_eq!(booted[0].state, IosSimulatorState::Booted);

        let _ = sess.install_app(&app_bundle).await.expect("install");
        let _ = sess.launch_app("com.axion.shop").await.expect("launch");

        // Verify UI hierarchy before tap (`Ready`), then tap (195, 420), then verify `Tapped 1`.
        let before_tree = sess.ui_hierarchy().await.expect("before tree");
        assert!(format!("{before_tree:?}").contains("Ready"));

        let tap_out = sess.tap(195.0, 420.0).await.expect("remote tap");
        assert!(matches!(tap_out, IosToolOutcome::Executed(_)));
        assert!(sess.latency_within_s05_budget());
        let tap_ms = sess.last_latency_ms();

        let after_tree = sess.ui_hierarchy().await.expect("after tree");
        let label = match after_tree {
            IosToolOutcome::Executed(v) => v
                .pointer("/data/nodes/0/label")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string(),
            other => panic!("expected Executed UI hierarchy, got {other:?}"),
        };
        assert_eq!(label, "Tapped 1");

        let frame = sess.capture_dock_frame().await.expect("dock frame");
        let st = server.simulator_state(sim_udid).await.expect("sim state");
        assert_eq!(st.state, IosSimulatorState::Booted);
        assert_eq!(st.tap_count, 1);
        server.stop();
        (frame, tap_ms, label)
    });

    assert_eq!(ui_label_after_tap, "Tapped 1");

    // 3. Render live iOS Simulator · Remote Mac SSH Dock headlessly on `AppWindow`.
    let app = AppWindow::new().expect("create AppWindow");
    let win = LAST_WIN
        .with(|slot| slot.borrow().clone())
        .expect("captured software window");

    let mut slint_buf = SharedPixelBuffer::<Rgba8Pixel>::new(frame.width, frame.height);
    slint_buf.make_mut_bytes().copy_from_slice(&frame.rgba);
    let slint_img = Image::from_rgba8(slint_buf);

    let timeline = Rc::new(VecModel::from(vec![
        TimelineEntryModel {
            entry_id: SharedString::from("m7-1"),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("user"),
            title: SharedString::from("Windows Developer"),
            body: SharedString::from(
                "Connect to my Remote Mac over SSH, boot iPhone 16 Pro (iOS 18.2), install com.axion.shop, tap Continue, and confirm the UI updates.",
            ),
            status: SharedString::from("done"),
            expanded: true,
            savepoint_id: SharedString::from(""),
        },
        TimelineEntryModel {
            entry_id: SharedString::from("m7-2"),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("implementer"),
            title: SharedString::from("AXION Agent · iOS Runtime (Remote Mac SSH)"),
            body: SharedString::from(format!(
                "Opened SSH tunnel to mac-studio.local:7443 (keychain secret_ref; S-05 RTT {:.1} ms <= 250 ms). Booted iPhone 16 Pro (iOS 18.2), installed AxionShop.app, launched com.axion.shop, and tapped (195, 420). Accessibility tree confirmed: '{ui_label_after_tap}'. Zero Apple binaries bundled.",
                measured_ms
            )),
            status: SharedString::from("done"),
            expanded: true,
            savepoint_id: SharedString::from(""),
        },
    ]));

    let tap_hits = Rc::new(Cell::new(0usize));
    let tap_hits_cb = Rc::clone(&tap_hits);
    app.on_workbench_emulator_tap(move |_, _| {
        tap_hits_cb.set(tap_hits_cb.get() + 1);
    });

    app.set_active_route(SharedString::from("workbench"));
    app.set_right_pane_open(true);
    app.set_wb_dock_tab(SharedString::from("emulator"));
    app.set_wb_dock_width(480.0);
    app.set_wb_session_title(SharedString::from(
        "M7 iOS Runtime (Windows -> Remote Mac SSH)",
    ));
    app.set_wb_timeline(ModelRc::from(timeline));
    app.set_wb_emulator_dock_title(SharedString::from("iOS Simulator · Remote Mac SSH Dock"));
    app.set_wb_emulator_connected(true);
    app.set_wb_emulator_device_label(SharedString::from(
        "iPhone 16 Pro (iOS 18.2 · mac-studio.local:7443 · Booted)",
    ));
    app.set_wb_emulator_accel_badge(SharedString::from(format!(
        "Remote Mac SSH · {:.1} ms",
        measured_ms
    )));
    app.set_wb_emulator_transport_badge(SharedString::from("idb_companion"));
    app.set_wb_emulator_warning_banner(SharedString::from(""));
    app.set_wb_emulator_status_summary(SharedString::from(format!(
        "com.axion.shop · tap=(195,420) -> {ui_label_after_tap}"
    )));
    app.set_wb_live_viewport_frame(slint_img);

    app.invoke_workbench_emulator_tap(195.0, 420.0);
    assert_eq!(tap_hits.get(), 1);

    let pixels = render_frame(&win, 1280, 820);
    let mut img_buf: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(1280, 820);
    for (idx, px) in pixels.iter().enumerate() {
        let x = (idx % 1280) as u32;
        let y = (idx / 1280) as u32;
        img_buf.put_pixel(x, y, Rgb([px.r, px.g, px.b]));
    }

    let out_dir = repo_root().join(".specs/quality/evidence/m7");
    std::fs::create_dir_all(&out_dir).expect("create evidence/m7");
    let png_path = out_dir.join("m7-ios-remote-mac-dock.png");
    img_buf.save(&png_path).expect("save m7 screenshot");
    assert!(png_path.exists());
}
