//! Honest Cross-Platform iOS Virtual Device Engine (`T023`, `ADR-006`, `INV-015`).
//!
//! - **macOS**: Native `xcrun simctl` + `CoreSimulator` + `idb`.
//! - **Windows & Linux**: Remote macOS Bridge (`axion-ios-bridge` over mTLS LAN / SSH / WebRTC)
//!   and pluggable Cloud Virtual Device Adapters (`ExpoSimulator`, `Appetize`, `Corellium`).

use crate::MobileError;
use axion_storage::schema::{RuntimeDeviceKind, RuntimeDeviceRecord};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};

/// Compile-time/runtime desktop host operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostOs {
    MacOs,
    Linux,
    Windows,
}

impl HostOs {
    /// Returns the active compile-time host OS.
    #[must_use]
    pub const fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            Self::Linux
        }
    }
}

/// Capabilities reported by `mobile.ios.host_capabilities` (`api.yaml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IosHostCapabilities {
    pub host_os: HostOs,
    pub native_simctl_available: bool,
    pub idb_available: bool,
    pub configured_bridges: Vec<String>,
    pub cloud_adapters: Vec<String>,
}

/// Encrypted transport backing `axion-ios-bridge` on Windows & Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IosBridgeTransport {
    MtlsLan,
    SshTunnel,
    WebRtc,
}

/// Configuration for connecting Windows/Linux AXION to a user's Mac or Cloud Mac.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteMacBridgeConfig {
    pub bridge_id: String,
    pub host: String,
    pub port: u16,
    pub transport: IosBridgeTransport,
    /// Opaque OS Keychain handle (NEVER raw SSH key or bearer token, `INV-012`).
    pub secret_ref: String,
}

/// Pluggable Cloud iOS Virtual Device adapters (`ADR-006`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IosCloudProvider {
    ExpoSimulator,
    Appetize,
    Corellium,
}

/// Pluggable trait implemented by authorized cloud iOS simulator providers.
pub trait IosCloudAdapter: Send + Sync {
    fn provider(&self) -> IosCloudProvider;
    fn start_session(
        &self,
        app_artifact_path: &str,
        device_model: &str,
    ) -> Result<String, MobileError>;
}

/// Built-in Expo Simulator cloud adapter descriptor.
#[derive(Debug, Default)]
pub struct ExpoSimulatorCloudAdapter;

impl IosCloudAdapter for ExpoSimulatorCloudAdapter {
    fn provider(&self) -> IosCloudProvider {
        IosCloudProvider::ExpoSimulator
    }

    fn start_session(
        &self,
        app_artifact_path: &str,
        device_model: &str,
    ) -> Result<String, MobileError> {
        if app_artifact_path.trim().is_empty() {
            return Err(MobileError::IosBridgeOffline(
                "missing app artifact path for Expo Simulator session".to_string(),
            ));
        }
        Ok(format!("cloud-ios:expo:{device_model}"))
    }
}

/// Probes host iOS virtualization capabilities honestly without illicit macOS VM workarounds.
#[must_use]
pub fn probe_ios_host_capabilities(configured_bridges: Vec<String>) -> IosHostCapabilities {
    let host_os = HostOs::current();
    #[cfg(target_os = "macos")]
    let (native_simctl_available, idb_available) = {
        let simctl = std::process::Command::new("xcrun")
            .args(["simctl", "help"])
            .output()
            .is_ok_and(|o| o.status.success());
        let idb = std::process::Command::new("idb")
            .arg("--help")
            .output()
            .is_ok_and(|o| o.status.success());
        (simctl, idb)
    };
    #[cfg(not(target_os = "macos"))]
    let (native_simctl_available, idb_available) = (false, false);

    IosHostCapabilities {
        host_os,
        native_simctl_available,
        idb_available,
        configured_bridges,
        cloud_adapters: vec![
            "expo_simulator".to_string(),
            "appetize".to_string(),
            "corellium".to_string(),
        ],
    }
}

/// Enforces `INV-015`: invokes native `xcrun simctl boot` strictly on macOS;
/// returns `AXION_ERR_IOS_UNSUPPORTED_HOST` on Windows and Linux.
pub fn boot_native_simctl(udid: &str) -> Result<String, MobileError> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("xcrun")
            .args(["simctl", "boot", udid])
            .output()
            .map_err(|err| MobileError::IosBridgeOffline(err.to_string()))?;
        if !out.status.success() {
            return Err(MobileError::IosBridgeOffline(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
        Ok(format!("ios-simctl:{udid}"))
    }

    #[cfg(not(target_os = "macos"))]
    {
        Err(MobileError::IosUnsupportedHost(format!(
            "cannot invoke xcrun simctl for '{udid}' on {:?}; configure axion-ios-bridge or a Cloud iOS Adapter instead",
            HostOs::current()
        )))
    }
}

/// Registers an encrypted Remote macOS Bridge (`axion-ios-bridge`) in `TABLE_RUNTIME_DEVICES`.
pub fn register_remote_ios_bridge(
    store: &AxionStore,
    config: &RemoteMacBridgeConfig,
) -> Result<RuntimeDeviceRecord, MobileError> {
    if config.host.trim().is_empty() || config.port == 0 {
        return Err(MobileError::IosBridgeOffline(
            "invalid remote macOS bridge host or port".to_string(),
        ));
    }
    let rec = RuntimeDeviceRecord {
        device_id: format!("ios-bridge:{}", config.bridge_id),
        kind: RuntimeDeviceKind::IosRemoteMacBridge,
        display_name: format!("Remote Mac Bridge ({})", config.host),
        target_spec_json: serde_json::to_string(config)
            .map_err(|err| MobileError::IosBridgeOffline(err.to_string()))?,
        last_status: "configured".to_string(),
        updated_at_ms: now_ms(),
    };
    store.upsert_runtime_device(&rec)?;
    Ok(rec)
}

/// Starts and records a Cloud iOS Virtual Device session via any [`IosCloudAdapter`].
pub fn start_cloud_ios_session(
    store: &AxionStore,
    adapter: &dyn IosCloudAdapter,
    app_artifact_path: &str,
    device_model: &str,
) -> Result<RuntimeDeviceRecord, MobileError> {
    let device_id = adapter.start_session(app_artifact_path, device_model)?;
    let rec = RuntimeDeviceRecord {
        device_id,
        kind: RuntimeDeviceKind::IosCloudAdapter,
        display_name: format!("Cloud iOS ({:?} · {device_model})", adapter.provider()),
        target_spec_json: serde_json::json!({
            "provider": adapter.provider(),
            "device_model": device_model,
            "app_artifact_path": app_artifact_path
        })
        .to_string(),
        last_status: "stream_ready".to_string(),
        updated_at_ms: now_ms(),
    };
    store.upsert_runtime_device(&rec)?;
    Ok(rec)
}
