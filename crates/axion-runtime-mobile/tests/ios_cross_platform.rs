//! Integration tests for `T023`: Honest Cross-Platform iOS Virtualization (`INV-015`).

use axion_runtime_mobile::ios::{
    ExpoSimulatorCloudAdapter, HostOs, IosBridgeTransport, RemoteMacBridgeConfig,
    boot_native_simctl, probe_ios_host_capabilities, register_remote_ios_bridge,
    start_cloud_ios_session,
};
use axion_storage::AxionStore;
use tempfile::tempdir;

#[test]
fn ios_cross_platform_enforces_host_guard_and_supports_remote_bridge_and_cloud_adapters()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("ios.redb"))?;

    let caps = probe_ios_host_capabilities(vec!["mac-studio-lan".to_string()]);
    assert_eq!(caps.cloud_adapters.len(), 3);

    // On Linux & Windows, native simctl MUST fail cleanly with AXION_ERR_IOS_UNSUPPORTED_HOST (INV-015).
    if HostOs::current() != HostOs::MacOs {
        assert!(!caps.native_simctl_available);
        let err = boot_native_simctl("SIM-UDID-123")
            .err()
            .ok_or("expected AXION_ERR_IOS_UNSUPPORTED_HOST on non-macOS")?;
        assert_eq!(err.code(), "AXION_ERR_IOS_UNSUPPORTED_HOST");
    }

    // Remote macOS Bridge (`axion-ios-bridge`) registers cleanly with opaque secret_ref.
    let bridge = register_remote_ios_bridge(
        &store,
        &RemoteMacBridgeConfig {
            bridge_id: "studio-m4".to_string(),
            host: "192.168.1.44".to_string(),
            port: 7443,
            transport: IosBridgeTransport::MtlsLan,
            secret_ref: "axion.ios.bridge.studio-m4".to_string(),
        },
    )?;
    assert_eq!(bridge.device_id, "ios-bridge:studio-m4");

    // Pluggable Cloud iOS Virtual Device Adapter starts cleanly.
    let cloud = start_cloud_ios_session(
        &store,
        &ExpoSimulatorCloudAdapter,
        "/tmp/AxionDemo.app.tar.gz",
        "iPhone-16-Pro",
    )?;
    assert_eq!(cloud.device_id, "cloud-ios:expo:iPhone-16-Pro");
    assert_eq!(cloud.last_status, "stream_ready");
    Ok(())
}
