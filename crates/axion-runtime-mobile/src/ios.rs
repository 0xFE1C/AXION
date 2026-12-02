//! Honest Cross-Platform iOS Virtual Device Engine (`Feature 012`, `ADR-0013`, `INV-015`,
//! closes GitHub Issue `#5` `[R00/R08]`):
//! - **macOS**: Async Xcode / CLT detection + non-blocking `xcrun simctl` + optional `idb_companion`
//!   (MIT; zero Apple binary redistribution, zero GPL-3.0 `AXe` bundling).
//! - **Windows & Linux**: Three shipped working paths — Remote Mac over SSH (`axion-ios-bridge`),
//!   live Cloud Device MCP adapter (zero fabricated session IDs), and cross-platform Android/Web.

use crate::MobileError;
use crate::ios_bridge::McpCloudIosClient;
use crate::ios_runtime::{
    DEFAULT_SIMCTL_TIMEOUT, XcodeDetectionReport, detect_xcode_installation,
    run_async_command_timeout,
};
use axion_storage::schema::{RuntimeDeviceKind, RuntimeDeviceRecord};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::json;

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

/// Capabilities reported by `mobile.ios.host_capabilities` (`api.yaml`, `REQ-012-01`, `REQ-012-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IosHostCapabilities {
    pub host_os: HostOs,
    pub xcode_detected: bool,
    pub xcode_version: Option<String>,
    pub native_simctl_available: bool,
    /// True only when BOTH `idb` CLI and `idb_companion` are verified (`R08` §4).
    pub idb_available: bool,
    pub configured_bridges: Vec<String>,
    pub cloud_adapters: Vec<String>,
    pub ships_apple_binaries: bool,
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

/// Pluggable Cloud iOS Virtual Device adapters (`ADR-0013`).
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

/// Honest Expo Simulator cloud adapter descriptor (`ADR-0013`, fixes GitHub Issue `#5`).
///
/// Refuses to fabricate a fake local session ID when no live cloud MCP endpoint is configured.
/// Use [`start_verified_cloud_ios_session`] with [`McpCloudIosClient`] for real cloud sessions.
#[derive(Debug, Default)]
pub struct ExpoSimulatorCloudAdapter;

impl IosCloudAdapter for ExpoSimulatorCloudAdapter {
    fn provider(&self) -> IosCloudProvider {
        IosCloudProvider::ExpoSimulator
    }

    fn start_session(
        &self,
        app_artifact_path: &str,
        _device_model: &str,
    ) -> Result<String, MobileError> {
        if app_artifact_path.trim().is_empty() {
            return Err(MobileError::IosBridgeOffline(
                "missing app artifact path for Expo Simulator session".to_string(),
            ));
        }
        Err(MobileError::IosBridgeOffline(
            "Expo Simulator cloud session requires a configured live Cloud iOS MCP endpoint (AXION never fabricates cloud session IDs; ADR-0013)."
                .to_string(),
        ))
    }
}

/// Non-blocking synchronous capability summary (never spawns blocking `std::process::Command`;
/// call [`probe_ios_host_capabilities_async`] for live macOS Xcode/`simctl`/`idb_companion` probing).
#[must_use]
pub fn probe_ios_host_capabilities(configured_bridges: Vec<String>) -> IosHostCapabilities {
    IosHostCapabilities {
        host_os: HostOs::current(),
        xcode_detected: false,
        xcode_version: None,
        native_simctl_available: false,
        idb_available: false,
        configured_bridges,
        cloud_adapters: vec![
            "xcodebuild_mcp".to_string(),
            "expo_simulator".to_string(),
            "appetize".to_string(),
            "corellium".to_string(),
        ],
        ships_apple_binaries: false,
    }
}

/// Performs real non-blocking async Xcode, `simctl`, and `idb_companion` probing with bounded
/// timeouts (`REQ-012-01`, `R08` §4, closes Issue `#5`).
pub async fn probe_ios_host_capabilities_async(
    configured_bridges: Vec<String>,
) -> (IosHostCapabilities, XcodeDetectionReport) {
    let report = detect_xcode_installation(DEFAULT_SIMCTL_TIMEOUT).await;
    let caps = IosHostCapabilities {
        host_os: report.host_os,
        xcode_detected: report.clt_installed && report.xcode_version.is_some(),
        xcode_version: report.xcode_version.clone(),
        native_simctl_available: report.simctl_ready,
        idb_available: report.idb_companion_ready,
        configured_bridges,
        cloud_adapters: vec![
            "xcodebuild_mcp".to_string(),
            "expo_simulator".to_string(),
            "appetize".to_string(),
            "corellium".to_string(),
        ],
        ships_apple_binaries: false,
    };
    (caps, report)
}

/// Enforces `INV-015` without blocking the UI thread: returns `AXION_ERR_IOS_UNSUPPORTED_HOST` on
/// Windows/Linux, and instructs callers on macOS to use [`boot_native_simctl_async`].
pub fn boot_native_simctl(udid: &str) -> Result<String, MobileError> {
    if HostOs::current() != HostOs::MacOs {
        return Err(MobileError::IosUnsupportedHost(format!(
            "cannot invoke xcrun simctl for '{udid}' on {:?}; use RemoteMacSsh, CloudDeviceMcp, or CrossPlatformAndroidWeb instead",
            HostOs::current()
        )));
    }
    Err(MobileError::IosBridgeOffline(
        "use async boot_native_simctl_async to avoid blocking the UI thread".to_string(),
    ))
}

/// Non-blocking async `xcrun simctl boot` with explicit bounded timeout (`REQ-012-01`, `R08` §4).
pub async fn boot_native_simctl_async(udid: &str) -> Result<String, MobileError> {
    if HostOs::current() != HostOs::MacOs {
        return Err(MobileError::IosUnsupportedHost(format!(
            "cannot invoke xcrun simctl for '{udid}' on {:?}; use RemoteMacSsh, CloudDeviceMcp, or CrossPlatformAndroidWeb instead",
            HostOs::current()
        )));
    }
    let (ok, _, err) =
        run_async_command_timeout("xcrun", &["simctl", "boot", udid], DEFAULT_SIMCTL_TIMEOUT)
            .await?;
    if !ok && !err.contains("Booted") {
        return Err(MobileError::IosBridgeOffline(err.trim().to_string()));
    }
    Ok(format!("ios-simctl:{udid}"))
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
        target_spec_json: json!({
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

/// Starts a real, server-verified Cloud iOS session via MCP JSON-RPC (`REQ-012-04`, `ADR-0013`)
/// and records the genuine server-issued session ID in `TABLE_RUNTIME_DEVICES`.
pub async fn start_verified_cloud_ios_session(
    store: &AxionStore,
    mcp_client: &McpCloudIosClient,
    app_artifact_path: &str,
    device_model: &str,
) -> Result<RuntimeDeviceRecord, MobileError> {
    if app_artifact_path.trim().is_empty() {
        return Err(MobileError::IosBridgeOffline(
            "missing app artifact path for Cloud iOS MCP session".to_string(),
        ));
    }
    let res = mcp_client
        .call_tool(
            "ios_cloud_start_session",
            json!({
                "app_artifact_path": app_artifact_path,
                "device_model": device_model
            }),
        )
        .await?;
    let session_id = res
        .get("session_id")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            MobileError::IosBridgeOffline(
                "cloud iOS MCP server did not return a valid session_id".to_string(),
            )
        })?;

    let rec = RuntimeDeviceRecord {
        device_id: format!("cloud-ios-mcp:{session_id}"),
        kind: RuntimeDeviceKind::IosCloudAdapter,
        display_name: format!("Cloud iOS MCP ({device_model})"),
        target_spec_json: json!({
            "session_id": session_id,
            "device_model": device_model,
            "app_artifact_path": app_artifact_path,
            "verified_mcp": true
        })
        .to_string(),
        last_status: "stream_ready".to_string(),
        updated_at_ms: now_ms(),
    };
    store.upsert_runtime_device(&rec)?;
    Ok(rec)
}
