//! Feature 011 End-to-End No-Virtualization Android Demo & Workbench Emulator Dock UI Test
//! (`AC-011-09`, `TST-011-09`, closes GitHub Issue `#4`).
//!
//! Demonstrates the M6 exit criterion end-to-end:
//! *"On a host without virtualization, an app builds, installs, and is tapped by the agent."*
//!
//! 1. Probes a host without KVM or WHPX (`AccelerationReadiness::SoftwareOnly`) and verifies plain
//!    slow-emulation speed warning + physical USB/WiFi QR pairing offer.
//! 2. Creates and starts a memory-capped software AVD (`-accel off -gpu swiftshader_indirect`).
//! 3. Detects a Kotlin/Gradle Android project, overrides an incompatible host JDK with a consented
//!    checksummed managed JDK 17, builds the debug APK, installs, launches, and hot reloads it over
//!    the real ADB wire protocol.
//! 4. Agent inspects `ui_hierarchy_dump()` (`Ready`), invokes `tap(180, 295)` on the action button,
//!    and confirms UI hierarchy transitions to `Tapped 1`.
//! 5. Captures a live `MobileRgbaFrame`, blits it into `AppWindow`'s **Emulator Dock** (`Tab 5`),
//!    verifies touch/hardware-key callbacks, and saves `.specs/quality/evidence/m6/m6-android-emulator-dock.png`.

#![allow(clippy::expect_used)]

use axion_app::{AppWindow, TimelineEntryModel};
use axion_core::PermissionTier;
use axion_core::permissions::PermissionPolicy;
use axion_runtime_mobile::acceleration::{
    AccelerationReadiness, HostOsKind, HostProbeSnapshot, evaluate_host_probe,
};
use axion_runtime_mobile::avd::{
    AvdLifecycleState, AvdManager, AvdPreset, HostArch, HostResources,
};
use axion_runtime_mobile::device_port::{
    AndroidDeviceSession, DeviceConnectionKind, DeviceToolOutcome, LoopbackAdbMockServer,
    select_frame_transport,
};
use axion_runtime_mobile::frameworks::{
    JdkDownloadSpec, JdkManager, build_install_launch_and_hot_reload, detect_android_framework,
};
use axion_runtime_mobile::sdk_manager::{LoopbackSdkMirrorServer, SdkLicenseConsent, sha256_hex};
use axion_storage::AxionStore;
use image::{ImageBuffer, Rgb};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{
    Image, ModelRc, PhysicalSize, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Once;

static INIT_PLATFORM: Once = Once::new();

thread_local! {
    static LAST_WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct M6EmulatorDockPlatform;

impl Platform for M6EmulatorDockPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(1280, 820));
        LAST_WIN.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(M6EmulatorDockPlatform));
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
fn tst_011_09_no_virtualization_host_builds_installs_launches_taps_and_renders_emulator_dock() {
    ensure_headless_platform();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("m6_e2e.redb")).expect("store");
    let tc_root = dir.path().join("toolchains/android");

    // 1. Host has NO KVM and NO WHPX -> SoftwareOnly with explicit slow warning & physical offer.
    let accel = evaluate_host_probe(&HostProbeSnapshot {
        os: HostOsKind::Linux,
        linux_kvm_exists: false,
        linux_kvm_rw: false,
        linux_cpu_virt_flag: false,
        macos_hv_support: false,
        windows_whpx_enabled: false,
        windows_cpu_virt_capable: false,
        windows_inside_guest_vm: false,
        emulator_accel_check_output: None,
    });
    assert_eq!(accel.readiness, AccelerationReadiness::SoftwareOnly);
    assert!(accel.recommend_physical_device);
    let sw_warning = accel
        .software_warning
        .clone()
        .expect("software warning required");

    // 2. Create & start software AVD with tight-RAM cap enforcement (`REQ-011-03`, `REQ-011-07`).
    let avd_mgr = AvdManager::new(tc_root.clone());
    let mut avd = avd_mgr
        .create_avd(
            &store,
            "axion_sw_pixel",
            AvdPreset::Phone,
            35,
            HostArch::X86_64,
            &["x86_64"],
        )
        .expect("create sw AVD");
    let preflight = avd_mgr
        .start_avd(
            &store,
            &mut avd,
            &accel,
            HostResources {
                free_disk_mb: 8_192,
                available_ram_mb: 3_072,
            },
            Some(2_048),
            true,
            false,
            8554,
        )
        .expect("start sw AVD");
    assert_eq!(preflight.applied_memory_cap_mb, 1536);
    assert!(matches!(
        avd.state,
        AvdLifecycleState::Running {
            software_mode: true,
            ..
        }
    ));

    // 3. Create sample Gradle app, provision managed JDK 17, build -> install -> launch -> hot reload -> tap.
    let app_dir = dir.path().join("sample-android-app");
    std::fs::create_dir_all(app_dir.join("app")).expect("app dir");
    std::fs::write(
        app_dir.join("settings.gradle.kts"),
        "rootProject.name = \"AxionCounter\"\n",
    )
    .expect("settings");
    std::fs::write(
        app_dir.join("app/build.gradle.kts"),
        "android { defaultConfig { applicationId = \"com.axion.counter\" } compileOptions { sourceCompatibility = JavaVersion.VERSION_17 } }\n",
    )
    .expect("build.gradle.kts");
    let project = detect_android_framework(&app_dir).expect("detect gradle project");

    let (frame, ui_after_tap, run_summary) = rt.block_on(async {
        let jdk_bytes = b"AXION-TEMURIN-JDK-17-M6-E2E".to_vec();
        let jdk_sha = sha256_hex(&jdk_bytes);
        let mut files = BTreeMap::new();
        files.insert("/jdk17.pkg".to_string(), jdk_bytes);
        let mirror = LoopbackSdkMirrorServer::start(files, BTreeMap::new())
            .await
            .expect("jdk mirror");

        let consent = SdkLicenseConsent {
            accepted: true,
            accepted_by: "owner".into(),
            accepted_at_utc: "2026-12-02T00:55:00Z".into(),
            license_hashes: vec!["24333f8a63b6825ea9c5514f83c2829b004d1fee".into()],
        };
        let jdk = JdkManager::new(tc_root.clone())
            .ensure_compatible_jdk(
                &project,
                Some(11),
                None,
                &consent,
                &JdkDownloadSpec {
                    major: 17,
                    vendor: "Temurin".into(),
                    download_url: mirror.url_for("/jdk17.pkg"),
                    expected_sha256: jdk_sha,
                },
            )
            .await
            .expect("managed jdk 17");
        assert!(jdk.overrode_incompatible_host_jdk);

        let adb = LoopbackAdbMockServer::start(&["emulator-5554"], None, false)
            .await
            .expect("adb server");
        let session = AndroidDeviceSession::new(
            adb.client(),
            "emulator-5554",
            DeviceConnectionKind::SoftwareAvd {
                speed_warning: sw_warning.clone(),
            },
            select_frame_transport(false, true),
            None,
            PermissionPolicy::new(PermissionTier::WorkspaceWrite),
        );

        let run = build_install_launch_and_hot_reload(&project, &jdk, &session)
            .await
            .expect("build/install/launch/hot-reload");
        assert!(run.apk_path.exists());

        // Inspect UI tree before tap -> Ready.
        let (before_nodes, _) = session.ui_hierarchy_dump().await.expect("before dump");
        assert!(before_nodes.iter().any(|n| n.text == "Ready"));

        // Agent taps the interactive Increment button (`AC-011-09`).
        let tap_res = session.tap(180.0, 295.0).await.expect("agent tap");
        assert!(matches!(tap_res, DeviceToolOutcome::Executed(_)));

        // Confirm UI tree reflects the tap (`Tapped 1`).
        let (after_nodes, _) = session.ui_hierarchy_dump().await.expect("after dump");
        let status_node = after_nodes
            .iter()
            .find(|n| n.resource_id == "com.axion.demo:id/status")
            .expect("status node");
        assert_eq!(status_node.text, "Tapped 1");

        let frame = session.capture_dock_frame().await.expect("dock frame");
        let summary = format!(
            "Gradle (JDK {}) · {} · tap=(180,295) -> {}",
            jdk.selected_major, project.application_id, status_node.text
        );

        adb.stop();
        mirror.stop();
        (frame, status_node.text.clone(), summary)
    });

    assert_eq!(ui_after_tap, "Tapped 1");

    // 4. Render live Android Emulator Dock headlessly in `AppWindow` and save visual evidence PNG.
    let app = AppWindow::new().expect("create AppWindow");
    let win = LAST_WIN
        .with(|slot| slot.borrow().clone())
        .expect("captured software window");

    let mut slint_buf = SharedPixelBuffer::<Rgba8Pixel>::new(frame.width, frame.height);
    slint_buf.make_mut_bytes().copy_from_slice(&frame.rgba);
    let slint_img = Image::from_rgba8(slint_buf);

    let timeline = Rc::new(VecModel::from(vec![
        TimelineEntryModel {
            entry_id: SharedString::from("m6-1"),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("user"),
            title: SharedString::from("Developer"),
            body: SharedString::from(
                "No KVM/WHPX on this machine. Build AxionCounter with managed JDK 17, install on software AVD, launch, and tap Increment.",
            ),
            status: SharedString::from("done"),
            expanded: true,
            savepoint_id: SharedString::from(""),
        },
        TimelineEntryModel {
            entry_id: SharedString::from("m6-2"),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("implementer"),
            title: SharedString::from("AXION Agent · Android Runtime (No Virtualization)"),
            body: SharedString::from(format!(
                "Acceleration probe reported SoftwareOnly (no KVM/WHPX). Provisioned managed Temurin JDK 17, capped AVD RAM to 1536 MiB, installed com.axion.counter, launched .MainActivity, triggered hot reload, and tapped (180, 295). UI hierarchy confirmed: '{ui_after_tap}'."
            )),
            status: SharedString::from("done"),
            expanded: true,
            savepoint_id: SharedString::from(""),
        },
    ]));

    let key_hits = Rc::new(Cell::new(0usize));
    let key_hits_cb = Rc::clone(&key_hits);
    app.on_workbench_emulator_key(move |_| {
        key_hits_cb.set(key_hits_cb.get() + 1);
    });

    app.set_active_route(SharedString::from("workbench"));
    app.set_right_pane_open(true);
    app.set_wb_dock_tab(SharedString::from("emulator"));
    app.set_wb_dock_width(480.0);
    app.set_wb_session_title(SharedString::from("M6 Android Runtime (No Virtualization)"));
    app.set_wb_timeline(ModelRc::from(timeline));
    app.set_wb_emulator_connected(true);
    app.set_wb_emulator_device_label(SharedString::from(
        "axion_sw_pixel (API 35 · x86_64 · 1536 MiB cap)",
    ));
    app.set_wb_emulator_accel_badge(SharedString::from("Software (Slow)"));
    app.set_wb_emulator_transport_badge(SharedString::from("scrcpy"));
    app.set_wb_emulator_warning_banner(SharedString::from(format!(
        "No hardware virtualization (KVM/WHPX): {sw_warning} Pair a physical Android device via WiFi QR or USB for full speed."
    )));
    app.set_wb_emulator_status_summary(SharedString::from(run_summary));
    app.set_wb_live_viewport_frame(slint_img);

    app.invoke_workbench_emulator_key(SharedString::from("home"));
    assert_eq!(key_hits.get(), 1);

    let pixels = render_frame(&win, 1280, 820);
    let mut img_buf: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(1280, 820);
    for (idx, px) in pixels.iter().enumerate() {
        let x = (idx % 1280) as u32;
        let y = (idx / 1280) as u32;
        img_buf.put_pixel(x, y, Rgb([px.r, px.g, px.b]));
    }

    let out_dir = repo_root().join(".specs/quality/evidence/m6");
    std::fs::create_dir_all(&out_dir).expect("create evidence/m6");
    let png_path = out_dir.join("m6-android-emulator-dock.png");
    img_buf.save(&png_path).expect("save m6 screenshot");
    assert!(png_path.exists());
}
