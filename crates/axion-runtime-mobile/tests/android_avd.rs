//! Integration tests for `T022`: Zero-Android-Studio CLI layout, KVM/HVF/WHPX detection,
//! gRPC discovery ini parsing, touch/key input mapping, UIAutomator & Logcat filters.

use axion_runtime_mobile::android::{
    LogcatLevel, MobileInputEvent, default_android_toolchain_root, filter_logcat_lines,
    input_event_to_adb_args, inspect_android_toolchain, parse_emulator_grpc_ini,
    parse_uiautomator_nodes, provision_standalone_layout,
};
use axion_storage::AxionStore;
use tempfile::tempdir;

#[test]
fn android_avd_provisions_zero_studio_layout_parses_grpc_uiautomator_and_logcat()
-> Result<(), Box<dyn std::error::Error>> {
    // Canonical path stays strictly inside ~/.axion/toolchains/android (INV-014).
    let canonical = default_android_toolchain_root();
    assert!(canonical.ends_with(".axion/toolchains/android"));

    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("mob.redb"))?;
    let tc_root = dir.path().join("toolchains/android");

    // Before provisioning -> not installed.
    let before = inspect_android_toolchain(&tc_root);
    assert!(!before.installed);

    // Provision standalone layout without Android Studio.
    let dev = provision_standalone_layout(&store, &tc_root, "axion_pixel_9", 35, "x86_64")?;
    assert_eq!(dev.device_id, "android-avd:axion_pixel_9");

    let after = inspect_android_toolchain(&tc_root);
    assert!(after.installed);

    // Emulator gRPC discovery parsing (PIT-011).
    let ini = "port.serial=5554\ngrpc.port=8554\ngrpc.token=bearer-xyz-999\n";
    let disc = parse_emulator_grpc_ini(ini)?;
    assert_eq!(disc.grpc_port, 8554);
    assert_eq!(disc.grpc_token.as_deref(), Some("bearer-xyz-999"));

    // Bidirectional touch/swipe input translation.
    let tap_args = input_event_to_adb_args(&MobileInputEvent::Tap { x: 240.4, y: 612.8 });
    assert_eq!(tap_args, vec!["shell", "input", "tap", "240", "613"]);

    // UIAutomator XML inspection.
    let xml = r#"<hierarchy><node resource-id="com.axion:id/pay_btn" text="Checkout" class="android.widget.Button" bounds="[10,20][200,80]" clickable="true"/></hierarchy>"#;
    let elems = parse_uiautomator_nodes(xml);
    assert_eq!(elems.len(), 1);
    assert_eq!(elems[0].text, "Checkout");
    assert!(elems[0].clickable);

    // Filtered Logcat stream.
    let raw_logs = concat!(
        "11-28 12:00:01.000 100 100 D com.axion.app: debug noise\n",
        "11-28 12:00:02.000 100 100 E com.axion.app: NullPointerException in Checkout\n",
        "11-28 12:00:03.000 200 200 E com.other.pkg: unrelated crash\n"
    );
    let errs = filter_logcat_lines(raw_logs, LogcatLevel::E, Some("com.axion.app"));
    assert_eq!(errs.len(), 1);
    assert!(errs[0].contains("NullPointerException"));
    Ok(())
}
