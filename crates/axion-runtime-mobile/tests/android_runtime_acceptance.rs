//! Feature 011 (`011-android-runtime`) Integration Acceptance Suite (`TST-011-01`..`TST-011-08`,
//! `AC-011-01`..`AC-011-08`, `REQ-011-01`..`08`, `NFR-011-01`..`04`, `ADR-0012`, closes Issue `#4`).

#![allow(clippy::expect_used)]

use axion_core::PermissionTier;
use axion_core::permissions::PermissionPolicy;
use axion_runtime_mobile::HostHypervisor;
use axion_runtime_mobile::acceleration::{
    AccelerationReadiness, HostOsKind, HostProbeSnapshot, evaluate_host_probe,
    parse_accel_check_output,
};
use axion_runtime_mobile::android::{
    AndroidStreamTransport, LogcatLevel, MobileInputEvent, parse_emulator_grpc_ini,
};
use axion_runtime_mobile::avd::{
    AvdLifecycleState, AvdManager, AvdPreset, HostArch, HostResources, evaluate_avd_resources,
    read_avd_discovery_ini, resolve_avd_abi,
};
use axion_runtime_mobile::device_port::{
    AndroidDeviceSession, AndroidNetworkProfile, DeviceConnectionKind, DeviceToolOutcome,
    LoopbackAdbMockServer, PhysicalPairingOutcome, WifiQrPairingPayload,
    pair_physical_device_wifi_or_usb, select_frame_transport,
};
use axion_runtime_mobile::frameworks::{
    AndroidFramework, JdkDownloadSpec, JdkManager, build_install_launch_and_hot_reload,
    detect_android_framework,
};
use axion_runtime_mobile::sdk_manager::{
    AndroidCliDialect, AndroidSdkComponent, LoopbackSdkMirrorServer, ProvisionOutcome,
    SdkComponentSpec, SdkLicenseConsent, SdkRuntimeManager, sha256_hex,
};
use axion_storage::AxionStore;
use std::collections::BTreeMap;
use tempfile::tempdir;

fn accepted_consent() -> SdkLicenseConsent {
    SdkLicenseConsent {
        accepted: true,
        accepted_by: "test-owner".to_string(),
        accepted_at_utc: "2026-12-02T00:50:00Z".to_string(),
        license_hashes: vec![
            "24333f8a63b6825ea9c5514f83c2829b004d1fee".to_string(),
            "d56f5187479451eabf01fb78af6dfcb131a6481e".to_string(),
        ],
    }
}

#[tokio::test]
async fn tst_011_01_sdk_provisioning_consent_resume_checksum_manual_fallback_and_uninstall() {
    let dir = tempdir().expect("tempdir");
    let tc_root = dir.path().join("axion-sdk");
    let mgr = SdkRuntimeManager::new(tc_root.clone(), 35, "x86_64").expect("sdk manager");

    // 1. Refuse provisioning when explicit license consent is missing (`NFR-011-04`).
    let rejected_consent = SdkLicenseConsent {
        accepted: false,
        accepted_by: "user".into(),
        accepted_at_utc: "2026-12-02T00:50:00Z".into(),
        license_hashes: vec![],
    };
    assert!(
        mgr.provision_components(&rejected_consent, &[], None)
            .await
            .is_err()
    );

    // 2. Serve all 6 SDK components over a loopback HTTP mirror; intentionally cut the first
    //    `platform-tools` transfer in half to prove resumable HTTP `Range` download (`NFR-011-01`).
    let mut files = BTreeMap::new();
    let mut specs = Vec::new();
    let mut truncate_first = BTreeMap::new();
    for comp in AndroidSdkComponent::all() {
        let pkg_id = comp.package_id(35, "x86_64");
        let path = format!("/{}.bin", pkg_id.replace(';', "_"));
        let payload = format!("AXION-SDK-ARCHIVE::{pkg_id}::{}", "payload".repeat(64)).into_bytes();
        let digest = sha256_hex(&payload);
        if comp == AndroidSdkComponent::PlatformTools {
            truncate_first.insert(path.clone(), payload.len() / 2);
        }
        files.insert(path.clone(), payload.clone());
        specs.push((comp, pkg_id, path, digest, payload.len() as u64));
    }

    let mirror = LoopbackSdkMirrorServer::start(files, truncate_first)
        .await
        .expect("mirror start");
    let component_specs: Vec<SdkComponentSpec> = specs
        .iter()
        .map(|(comp, pkg_id, path, digest, size)| SdkComponentSpec {
            component: *comp,
            package_id: pkg_id.clone(),
            download_url: mirror.url_for(path),
            expected_sha256: digest.clone(),
            expected_bytes: *size,
        })
        .collect();

    // First attempt hits truncated `platform-tools` -> non-dead-end fallback with saved `.part` bytes (`REQ-011-01` §8).
    let first = mgr
        .provision_components(&accepted_consent(), &component_specs, Some(10_000_000))
        .await
        .expect("first provision");
    match first {
        ProvisionOutcome::FallbackRequired(fb) => {
            assert_eq!(fb.failed_component, AndroidSdkComponent::PlatformTools);
            assert!(fb.resume_available);
            assert!(fb.partial_bytes_saved > 0);
            assert!(!fb.manual_sdk_path_hint.is_empty());
        }
        ProvisionOutcome::Provisioned(_) => {
            panic!("expected truncated download to trigger resume fallback")
        }
    }

    // Second attempt resumes from `.part` via HTTP `Range` (`206 Partial Content`), verifies SHA-256,
    // writes license acceptance + all 6 components (`AC-011-01`).
    let second = mgr
        .provision_components(&accepted_consent(), &component_specs, Some(10_000_000))
        .await
        .expect("resumed provision");
    let receipt = match second {
        ProvisionOutcome::Provisioned(r) => r,
        ProvisionOutcome::FallbackRequired(fb) => panic!("unexpected fallback on resume: {fb:?}"),
    };
    assert!(receipt.zero_android_studio);
    assert_eq!(receipt.components.len(), 6);
    assert!(receipt.license_record_path.exists());
    let pt = receipt
        .components
        .iter()
        .find(|c| c.component == AndroidSdkComponent::PlatformTools)
        .expect("platform-tools receipt");
    assert!(
        pt.resumed_from_bytes > 0,
        "platform-tools must have resumed from partial download"
    );
    for c in &receipt.components {
        assert!(c.install_dir.join("source.properties").exists());
    }

    // Verify dual CLI dialect adapter (`android sdk` vs legacy `sdkmanager`, `ADR-0012`).
    let legacy_cmd = mgr.build_install_command(
        AndroidCliDialect::LegacySdkManager,
        &["platform-tools".into()],
    );
    assert_eq!(legacy_cmd[0], "sdkmanager");
    let modern_cmd =
        mgr.build_install_command(AndroidCliDialect::AndroidCli, &["platform-tools".into()]);
    assert_eq!(&modern_cmd[..3], &["android", "sdk", "install"]);

    // Verify corrupted checksum is rejected cleanly (`NFR-011-01`).
    let mut bad_spec = component_specs[0].clone();
    bad_spec.expected_sha256 = "0".repeat(64);
    assert!(
        mgr.provision_components(&accepted_consent(), &[bad_spec], None)
            .await
            .is_err()
    );

    // Verify manual SDK path attachment works (`REQ-011-01` §8).
    let attached = SdkRuntimeManager::attach_manual_sdk_root(&tc_root).expect("attach manual sdk");
    assert_eq!(attached, AndroidCliDialect::LegacySdkManager);

    // Clean uninstall leaves zero managed files (`AC-011-01`).
    mgr.uninstall_managed_toolchain().expect("uninstall");
    assert!(!tc_root.exists());

    mirror.stop();
}

#[test]
fn tst_011_02_acceleration_probe_reports_supported_fixable_and_software_only_per_os() {
    // Linux: Supported (KVM R/W), Fixable (permission), SoftwareOnly (no KVM/vmx).
    let linux_ok = evaluate_host_probe(&HostProbeSnapshot {
        os: HostOsKind::Linux,
        linux_kvm_exists: true,
        linux_kvm_rw: true,
        linux_cpu_virt_flag: true,
        macos_hv_support: false,
        windows_whpx_enabled: false,
        windows_cpu_virt_capable: false,
        windows_inside_guest_vm: false,
        emulator_accel_check_output: None,
    });
    assert_eq!(linux_ok.readiness, AccelerationReadiness::Supported);
    assert_eq!(linux_ok.hypervisor, HostHypervisor::Kvm);

    let linux_fix = evaluate_host_probe(&HostProbeSnapshot {
        os: HostOsKind::Linux,
        linux_kvm_exists: true,
        linux_kvm_rw: false,
        linux_cpu_virt_flag: true,
        macos_hv_support: false,
        windows_whpx_enabled: false,
        windows_cpu_virt_capable: false,
        windows_inside_guest_vm: false,
        emulator_accel_check_output: None,
    });
    assert_eq!(linux_fix.readiness, AccelerationReadiness::Fixable);
    assert!(
        linux_fix
            .remediation_steps
            .iter()
            .any(|s| s.contains("usermod"))
    );

    let linux_sw = evaluate_host_probe(&HostProbeSnapshot {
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
    assert_eq!(linux_sw.readiness, AccelerationReadiness::SoftwareOnly);
    assert!(linux_sw.software_warning.is_some());
    assert!(linux_sw.recommend_physical_device);

    // Windows (closes Issue `#4` — never hardcodes WHPX!): Supported, Fixable, and VM SoftwareOnly.
    let win_ok = evaluate_host_probe(&HostProbeSnapshot {
        os: HostOsKind::Windows,
        linux_kvm_exists: false,
        linux_kvm_rw: false,
        linux_cpu_virt_flag: false,
        macos_hv_support: false,
        windows_whpx_enabled: true,
        windows_cpu_virt_capable: true,
        windows_inside_guest_vm: false,
        emulator_accel_check_output: None,
    });
    assert_eq!(win_ok.readiness, AccelerationReadiness::Supported);
    assert_eq!(win_ok.hypervisor, HostHypervisor::Whpx);

    let win_fix = evaluate_host_probe(&HostProbeSnapshot {
        os: HostOsKind::Windows,
        linux_kvm_exists: false,
        linux_kvm_rw: false,
        linux_cpu_virt_flag: false,
        macos_hv_support: false,
        windows_whpx_enabled: false,
        windows_cpu_virt_capable: true,
        windows_inside_guest_vm: false,
        emulator_accel_check_output: None,
    });
    assert_eq!(win_fix.readiness, AccelerationReadiness::Fixable);
    assert_eq!(win_fix.hypervisor, HostHypervisor::Unavailable);
    assert!(
        win_fix
            .remediation_steps
            .iter()
            .any(|s| s.contains("HypervisorPlatform"))
    );

    let win_vm = evaluate_host_probe(&HostProbeSnapshot {
        os: HostOsKind::Windows,
        linux_kvm_exists: false,
        linux_kvm_rw: false,
        linux_cpu_virt_flag: false,
        macos_hv_support: false,
        windows_whpx_enabled: false,
        windows_cpu_virt_capable: false,
        windows_inside_guest_vm: true,
        emulator_accel_check_output: None,
    });
    assert_eq!(win_vm.readiness, AccelerationReadiness::SoftwareOnly);
    assert_eq!(win_vm.hypervisor, HostHypervisor::Unavailable);
    assert!(win_vm.reason.contains("guest VM"));
    assert!(win_vm.software_warning.is_some());

    // macOS: Supported (HVF) and SoftwareOnly.
    let mac_ok = evaluate_host_probe(&HostProbeSnapshot {
        os: HostOsKind::MacOs,
        linux_kvm_exists: false,
        linux_kvm_rw: false,
        linux_cpu_virt_flag: false,
        macos_hv_support: true,
        windows_whpx_enabled: false,
        windows_cpu_virt_capable: false,
        windows_inside_guest_vm: false,
        emulator_accel_check_output: None,
    });
    assert_eq!(mac_ok.readiness, AccelerationReadiness::Supported);
    assert_eq!(mac_ok.hypervisor, HostHypervisor::Hvf);

    // Sanctioned `emulator -accel-check` output parser (`R07`).
    let parsed = parse_accel_check_output(
        HostOsKind::Linux,
        "accel:\n0\nKVM (version 12) is installed and usable.\n",
    )
    .expect("parsed accel-check");
    assert_eq!(parsed.readiness, AccelerationReadiness::Supported);
    assert_eq!(parsed.hypervisor, HostHypervisor::Kvm);
}

#[test]
fn tst_011_03_avd_presets_abi_matching_fallback_and_full_lifecycle() {
    let dir = tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("avd.redb")).expect("store");
    let mgr = AvdManager::new(dir.path().join("android-sdk"));

    // Exact host ABI match across presets (Phone, Tablet, Foldable).
    let mut phone = mgr
        .create_avd(
            &store,
            "axion_phone_35",
            AvdPreset::Phone,
            35,
            HostArch::X86_64,
            &["x86_64", "arm64-v8a"],
        )
        .expect("create phone AVD");
    assert!(phone.abi.exact_host_match);
    assert_eq!(phone.abi.selected_abi, "x86_64");
    assert!(phone.abi.warning.is_none());

    let tablet = mgr
        .create_avd(
            &store,
            "axion_tablet_35",
            AvdPreset::Tablet,
            35,
            HostArch::Arm64,
            &["arm64-v8a"],
        )
        .expect("create tablet AVD");
    assert_eq!(tablet.abi.selected_abi, "arm64-v8a");

    // Closest ABI fallback with explicit warning (`REQ-011-03` §8: arm64 host with x86_64-only image).
    let foldable = mgr
        .create_avd(
            &store,
            "axion_fold_35",
            AvdPreset::Foldable,
            35,
            HostArch::Arm64,
            &["x86_64"],
        )
        .expect("create foldable AVD");
    assert!(!foldable.abi.exact_host_match);
    assert_eq!(foldable.abi.selected_abi, "x86_64");
    assert!(
        foldable
            .abi
            .warning
            .as_deref()
            .is_some_and(|w| w.contains("closest supported ABI"))
    );

    let mismatch = resolve_avd_abi(HostArch::X86_64, &["arm64-v8a"]).expect("abi resolve");
    assert!(!mismatch.exact_host_match);
    assert_eq!(mismatch.selected_abi, "arm64-v8a");

    // Start -> discovery ini -> save snapshot -> mutate userdata -> restore snapshot -> stop -> wipe.
    let accel = evaluate_host_probe(&HostProbeSnapshot {
        os: HostOsKind::Linux,
        linux_kvm_exists: true,
        linux_kvm_rw: true,
        linux_cpu_virt_flag: true,
        macos_hv_support: false,
        windows_whpx_enabled: false,
        windows_cpu_virt_capable: false,
        windows_inside_guest_vm: false,
        emulator_accel_check_output: None,
    });
    let res = HostResources {
        free_disk_mb: 32_768,
        available_ram_mb: 16_384,
    };
    let preflight = mgr
        .start_avd(&store, &mut phone, &accel, res, None, true, false, 8554)
        .expect("start AVD");
    assert_eq!(preflight.applied_memory_cap_mb, 2048);
    assert!(matches!(
        phone.state,
        AvdLifecycleState::Running {
            grpc_port: 8554,
            software_mode: false,
            ..
        }
    ));

    let ini = read_avd_discovery_ini(&phone.avd_dir).expect("read discovery ini");
    let disc = parse_emulator_grpc_ini(&ini).expect("parse ini");
    assert_eq!(disc.grpc_port, 8554);

    mgr.save_snapshot(&mut phone, "clean_boot")
        .expect("save snapshot");
    std::fs::write(phone.avd_dir.join("userdata-qemu.img"), b"mutated-state").expect("mutate");
    mgr.restore_snapshot(&phone, "clean_boot")
        .expect("restore snapshot");
    let restored = std::fs::read(phone.avd_dir.join("userdata-qemu.img")).expect("read userdata");
    assert_eq!(restored, b"axion-avd-userdata-v1");

    mgr.stop_avd(&store, &mut phone).expect("stop AVD");
    assert_eq!(phone.state, AvdLifecycleState::Stopped);

    mgr.wipe_avd(&store, &mut phone).expect("wipe AVD");
    assert!(phone.snapshots.is_empty());
}

#[tokio::test]
async fn tst_011_04_emulator_frame_stream_fallbacks_and_input_forwarding_budget() {
    // Transport fallback chain (`ADR-0012`, `REQ-011-04` §8): gRPC -> scrcpy -> ADB screenshot poll.
    let t_grpc = select_frame_transport(true, true);
    assert_eq!(t_grpc.transport, AndroidStreamTransport::Grpc);
    assert!(t_grpc.warning.is_none());

    let t_scrcpy = select_frame_transport(false, true);
    assert_eq!(t_scrcpy.transport, AndroidStreamTransport::Scrcpy);
    assert!(t_scrcpy.warning.is_some());

    let t_poll = select_frame_transport(false, false);
    assert_eq!(t_poll.transport, AndroidStreamTransport::AdbScreenshotPoll);
    assert!(
        t_poll
            .warning
            .as_deref()
            .is_some_and(|w| w.contains("ADB screenshot polling"))
    );

    // Boot loopback ADB server and test full frame delivery + touch/keyboard/rotation/back/home input.
    let server = LoopbackAdbMockServer::start(&["emulator-5554"], None, false)
        .await
        .expect("adb server");
    let session = AndroidDeviceSession::new(
        server.client(),
        "emulator-5554",
        DeviceConnectionKind::AcceleratedAvd {
            hypervisor: HostHypervisor::Kvm,
        },
        t_grpc,
        Some(parse_emulator_grpc_ini("grpc.port=8554\ngrpc.token=tok\n").expect("ini")),
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );

    let frame = session.capture_dock_frame().await.expect("capture frame");
    assert_eq!(frame.width, 360);
    assert_eq!(frame.height, 640);
    assert_eq!(frame.rgba.len(), (360 * 640 * 4) as usize);

    let inputs = vec![
        MobileInputEvent::Tap { x: 180.0, y: 295.0 },
        MobileInputEvent::TextInput {
            text: "axion".into(),
        },
        MobileInputEvent::KeyPress {
            key_code: "KEYCODE_ENTER".into(),
        },
        MobileInputEvent::Rotate,
        MobileInputEvent::Back,
        MobileInputEvent::Home,
    ];
    let metrics = session
        .run_stream_benchmark(12, &inputs)
        .await
        .expect("benchmark");
    assert!(
        metrics.meets_budget,
        "S-04 budget missed: fps={:.1} input_ms={:.2}",
        metrics.fps, metrics.avg_input_latency_ms
    );

    let dev = server
        .device_state("emulator-5554")
        .await
        .expect("device state");
    assert_eq!(dev.last_tap, Some((180, 295)));
    assert_eq!(dev.last_text.as_deref(), Some("axion"));
    assert_eq!(dev.last_key.as_deref(), Some("KEYCODE_HOME"));
    assert_eq!(dev.orientation, "landscape");

    server.stop();
}

#[tokio::test]
async fn tst_011_05_agent_android_tools_all_fifteen_capabilities_permissions_and_fallback() {
    let dir = tempdir().expect("tempdir");
    let server = LoopbackAdbMockServer::start(&["emulator-5554"], None, false)
        .await
        .expect("adb server");
    let mut session = AndroidDeviceSession::new(
        server.client(),
        "emulator-5554",
        DeviceConnectionKind::AcceleratedAvd {
            hypervisor: HostHypervisor::Kvm,
        },
        select_frame_transport(true, true),
        None,
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );

    let apk = dir.path().join("demo.apk");
    std::fs::write(&apk, b"fake-apk").expect("write apk");
    let rec_out = dir.path().join("capture.mp4");

    // Invoke all 15 tools (`REQ-011-05`) and verify `"untrusted_data": true` on every response.
    let checks = vec![
        session.install_package(&apk).await.expect("1 install"),
        session
            .launch_app("com.axion.demo", ".MainActivity")
            .await
            .expect("2 launch"),
        session.tap(180.0, 295.0).await.expect("3 tap"),
        session
            .swipe(100.0, 500.0, 100.0, 120.0, 250)
            .await
            .expect("4 swipe"),
        session.type_text("hello_axion").await.expect("5 type"),
        session.press_key("KEYCODE_BACK").await.expect("6 key"),
        session.screenshot().await.expect("7 screenshot").1,
        session.ui_hierarchy_dump().await.expect("8 ui hierarchy").1,
        session
            .filtered_logcat(LogcatLevel::E, Some("com.axion.demo"))
            .await
            .expect("9 logcat"),
        session.screen_record(3, &rec_out).await.expect("10 record"),
        session
            .set_orientation("landscape")
            .await
            .expect("11 orientation"),
        session.set_locale("id-ID").await.expect("12 locale"),
        session
            .set_network_conditions(AndroidNetworkProfile::Lte)
            .await
            .expect("13 network"),
        session
            .grant_permission("com.axion.demo", "android.permission.CAMERA")
            .await
            .expect("14 grant"),
        session
            .shell("getprop ro.build.version.release", true)
            .await
            .expect("15 approved shell"),
    ];
    assert_eq!(checks.len(), 15);
    assert!(rec_out.exists());

    for outcome in checks {
        match outcome {
            DeviceToolOutcome::Executed(val) => {
                assert_eq!(
                    val["untrusted_data"], true,
                    "tool output must be untrusted: {val}"
                );
            }
            other => panic!("expected Executed, got {other:?}"),
        }
    }

    // Unapproved shell under `WorkspaceWrite` is rejected (`Constitution Art. III.2`).
    assert!(
        session
            .shell("getprop ro.build.version.release", false)
            .await
            .is_err()
    );

    // Unsupported capability reports specific gap + closest alternative (`REQ-011-05` §8).
    session.mark_unsupported_tool("set_network_conditions");
    match session
        .set_network_conditions(AndroidNetworkProfile::Offline)
        .await
        .expect("unsupported fallback")
    {
        DeviceToolOutcome::UnsupportedFallback {
            requested_tool,
            reason,
            closest_alternative,
        } => {
            assert_eq!(requested_tool, "set_network_conditions");
            assert!(reason.contains("not supported"));
            assert!(!closest_alternative.is_empty());
        }
        other => panic!("expected UnsupportedFallback, got {other:?}"),
    }

    server.stop();
}

#[tokio::test]
async fn tst_011_06_framework_detection_managed_jdk_override_build_install_launch_hot_reload() {
    let dir = tempdir().expect("tempdir");

    // Detect Flutter, React Native/Expo, and Kotlin/Java (Gradle).
    let flutter_dir = dir.path().join("flutter_proj");
    std::fs::create_dir_all(&flutter_dir).expect("mkdir");
    std::fs::write(
        flutter_dir.join("pubspec.yaml"),
        "name: demo\ndependencies:\n  flutter:\n    sdk: flutter\n",
    )
    .expect("pubspec");
    let fl = detect_android_framework(&flutter_dir).expect("detect flutter");
    assert_eq!(fl.framework, AndroidFramework::Flutter);

    let rn_dir = dir.path().join("expo_proj");
    std::fs::create_dir_all(&rn_dir).expect("mkdir");
    std::fs::write(
        rn_dir.join("package.json"),
        r#"{"name":"expo-demo","dependencies":{"expo":"^52.0.0","react-native":"0.76.0"}}"#,
    )
    .expect("package.json");
    let rn = detect_android_framework(&rn_dir).expect("detect expo");
    assert_eq!(rn.framework, AndroidFramework::ReactNativeExpo);
    assert!(rn.is_expo);

    let gradle_dir = dir.path().join("gradle_proj");
    std::fs::create_dir_all(gradle_dir.join("app")).expect("mkdir");
    std::fs::write(
        gradle_dir.join("settings.gradle.kts"),
        "rootProject.name = \"Demo\"\n",
    )
    .expect("settings");
    std::fs::write(
        gradle_dir.join("app/build.gradle.kts"),
        "android { defaultConfig { applicationId = \"com.axion.shop\" } compileOptions { sourceCompatibility = JavaVersion.VERSION_17 } }\n",
    )
    .expect("gradle");
    let gr = detect_android_framework(&gradle_dir).expect("detect gradle");
    assert_eq!(gr.framework, AndroidFramework::GradleKotlinJava);
    assert_eq!(gr.application_id, "com.axion.shop");
    assert_eq!(gr.required_jdk_major, 17);

    // Incompatible host JDK (JDK 23) -> provisions consented managed JDK 17 & documents choice (`REQ-011-06` §8).
    let jdk_bytes = b"AXION-MANAGED-TEMURIN-JDK-17-ARCHIVE".to_vec();
    let jdk_sha = sha256_hex(&jdk_bytes);
    let mut files = BTreeMap::new();
    files.insert("/jdk17.tar.gz".to_string(), jdk_bytes);
    let mirror = LoopbackSdkMirrorServer::start(files, BTreeMap::new())
        .await
        .expect("mirror");

    let jdk_mgr = JdkManager::new(dir.path().join("toolchain"));
    let decision = jdk_mgr
        .ensure_compatible_jdk(
            &gr,
            Some(23),
            None,
            &accepted_consent(),
            &JdkDownloadSpec {
                major: 17,
                vendor: "Temurin".into(),
                download_url: mirror.url_for("/jdk17.tar.gz"),
                expected_sha256: jdk_sha,
            },
        )
        .await
        .expect("managed jdk");
    assert_eq!(decision.selected_major, 17);
    assert!(decision.overrode_incompatible_host_jdk);
    assert!(decision.rationale.contains("Host JDK 23 is incompatible"));
    assert!(decision.jdk_home.join("jdk-decision.json").exists());

    // Build -> install -> launch -> hot reload against ADB session.
    let adb = LoopbackAdbMockServer::start(&["emulator-5554"], None, false)
        .await
        .expect("adb");
    let session = AndroidDeviceSession::new(
        adb.client(),
        "emulator-5554",
        DeviceConnectionKind::AcceleratedAvd {
            hypervisor: HostHypervisor::Kvm,
        },
        select_frame_transport(true, true),
        None,
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );
    let run = build_install_launch_and_hot_reload(&gr, &decision, &session)
        .await
        .expect("framework run");
    assert!(run.apk_path.exists());

    let dev = adb.device_state("emulator-5554").await.expect("dev");
    assert_eq!(dev.installed_packages.len(), 1);
    assert_eq!(
        dev.active_app.as_deref(),
        Some("com.axion.shop/.MainActivity")
    );
    assert_eq!(dev.hot_reload_count, 1);

    adb.stop();
    mirror.stop();
}

#[test]
fn tst_011_07_resource_warning_memory_cap_and_explicit_override_consent() {
    let tight = HostResources {
        free_disk_mb: 2_048,
        available_ram_mb: 3_072,
    };

    // Low disk & tight RAM -> warning emitted + safe memory cap (1536 MiB) automatically applied.
    let capped = evaluate_avd_resources(tight, AvdPreset::Tablet, Some(3072), true, false)
        .expect("capped preflight");
    assert!(
        capped
            .low_resource_warning
            .as_deref()
            .is_some_and(|w| w.contains("Low disk") && w.contains("Low memory"))
    );
    assert!(capped.cap_applied);
    assert_eq!(capped.applied_memory_cap_mb, 1536);

    // Explicit user override allows full requested RAM while keeping warning visible.
    let overridden = evaluate_avd_resources(tight, AvdPreset::Tablet, Some(3072), true, true)
        .expect("overridden preflight");
    assert!(overridden.cap_overridden_by_user);
    assert_eq!(overridden.applied_memory_cap_mb, 3072);

    // If memory cap cannot be enforced (`REQ-011-07` §8), refuses start unless explicit consent is given.
    assert!(evaluate_avd_resources(tight, AvdPreset::Phone, Some(2048), false, false).is_err());
    let forced = evaluate_avd_resources(tight, AvdPreset::Phone, Some(2048), false, true)
        .expect("consented un-capped");
    assert!(!forced.cap_applied);
    assert!(forced.cap_overridden_by_user);
}

#[tokio::test]
async fn tst_011_08_no_virtualization_offers_software_and_wifi_qr_usb_physical_parity() {
    // 1. No virtualization detected -> software warning + physical recommendation (`REQ-011-08`).
    let report = evaluate_host_probe(&HostProbeSnapshot {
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
    assert_eq!(report.readiness, AccelerationReadiness::SoftwareOnly);
    assert!(report.software_warning.is_some());
    assert!(report.recommend_physical_device);

    // 2. Generate WiFi ADB QR pairing payload (password hidden in redacted logs).
    let qr = WifiQrPairingPayload::generate("axion-adb-pair").expect("qr payload");
    assert!(qr.qr_uri.starts_with("WIFI:T:ADB;S:axion-adb-pair;P:"));
    assert!(qr.redacted_uri.contains("P:[REDACTED]"));
    assert!(!qr.redacted_uri.contains(&qr.qr_uri));

    // 3. Successful WiFi pairing connects physical device and runs identical agent tools as software AVD.
    let wifi_server = LoopbackAdbMockServer::start(&["emulator-5554"], Some("482913"), false)
        .await
        .expect("wifi adb");
    let paired = pair_physical_device_wifi_or_usb(
        &wifi_server.client(),
        "192.168.1.42:37123",
        "482913",
        "192.168.1.42:5555",
    )
    .await;
    let wifi_serial = match paired {
        PhysicalPairingOutcome::WifiConnected { serial, .. } => serial,
        other => panic!("expected WifiConnected, got {other:?}"),
    };

    let sw_session = AndroidDeviceSession::new(
        wifi_server.client(),
        "emulator-5554",
        DeviceConnectionKind::SoftwareAvd {
            speed_warning: report.software_warning.clone().unwrap_or_default(),
        },
        select_frame_transport(false, true),
        None,
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );
    let phys_session = AndroidDeviceSession::new(
        wifi_server.client(),
        wifi_serial.clone(),
        DeviceConnectionKind::PhysicalWifi {
            endpoint: wifi_serial.clone(),
        },
        select_frame_transport(false, true),
        None,
        PermissionPolicy::new(PermissionTier::WorkspaceWrite),
    );

    // Both software AVD and physical WiFi device share the exact same tool calls (`AC-011-08`).
    assert!(matches!(
        sw_session.tap(100.0, 200.0).await.expect("sw tap"),
        DeviceToolOutcome::Executed(_)
    ));
    assert!(matches!(
        phys_session.tap(100.0, 200.0).await.expect("phys tap"),
        DeviceToolOutcome::Executed(_)
    ));
    assert_eq!(
        wifi_server
            .device_state("emulator-5554")
            .await
            .expect("sw")
            .tap_count,
        1
    );
    assert_eq!(
        wifi_server
            .device_state(&wifi_serial)
            .await
            .expect("phys")
            .tap_count,
        1
    );
    wifi_server.stop();

    // 4. WiFi pairing failure automatically falls back to USB ADB + manual instructions card (`REQ-011-08` §8).
    let usb_server = LoopbackAdbMockServer::start(&["R5CX123456A"], Some("482913"), true)
        .await
        .expect("usb adb");
    let fallback = pair_physical_device_wifi_or_usb(
        &usb_server.client(),
        "192.168.1.42:37123",
        "482913",
        "192.168.1.42:5555",
    )
    .await;
    match fallback {
        PhysicalPairingOutcome::UsbFallback { card } => {
            assert_eq!(card.fallback_mode, "usb_adb");
            assert_eq!(card.detected_usb_serial.as_deref(), Some("R5CX123456A"));
            assert!(card.steps.len() >= 3);
        }
        other => panic!("expected UsbFallback, got {other:?}"),
    }
    usb_server.stop();
}
