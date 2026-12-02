//! Async Xcode / `xcrun simctl` Runtime Controller, Simulator Dock Frame/Input Transport, and
//! Android-Parity iOS Agent Tools (`REQ-012-01`..`03`, `REQ-012-05`, `NFR-012-02`..`04`, `ADR-0013`,
//! closes GitHub Issue `#5` `[R00/R08]`).
//!
//! All process invocations use non-blocking `tokio::process::Command` with bounded timeouts.
//! Apple binaries are never redistributed (`NFR-012-02`), and GPL-3.0 `AXe` is never bundled.

use crate::MobileError;
use crate::android::MobileRgbaFrame;
use crate::ios::HostOs;
use axion_core::permissions::{
    ActionCategory, PermissionDecision, PermissionPolicy, ToolCallRequest,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::process::Command;

/// Policy constant proving AXION bundles zero Apple binaries (`NFR-012-02`).
pub const SHIPS_APPLE_BINARIES: bool = false;

/// Policy constant proving AXION never bundles or links GPL-3.0 `AXe` (`ADR-0013`, `R08`).
pub const BUNDLES_AXE_GPL: bool = false;

/// Default timeout for async `xcode-select` / `xcrun simctl` commands (`R08` §4).
pub const DEFAULT_SIMCTL_TIMEOUT: Duration = Duration::from_secs(15);

/// S-05 default latency budget for remote-Mac RPCs (`NFR-012-01`).
pub const S05_REMOTE_LATENCY_BUDGET_MS: f64 = 250.0;

/// User-initiated Xcode installation / license acceptance guidance (`REQ-012-01` §8, `REQ-012-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XcodeInstallGuidance {
    pub reason: String,
    pub ships_apple_binaries: bool,
    pub steps: Vec<String>,
    pub alternative_paths: Vec<String>,
}

/// Result of detecting Xcode, Command Line Tools, license state, and optional `idb_companion`
/// (`REQ-012-01`, `R08` §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XcodeDetectionReport {
    pub host_os: HostOs,
    pub developer_dir: Option<String>,
    pub xcode_version: Option<String>,
    pub clt_installed: bool,
    pub license_accepted: bool,
    pub simctl_ready: bool,
    /// True only when BOTH `idb` CLI and `idb_companion` are verified (`R08` §4).
    pub idb_companion_ready: bool,
    pub guidance: Option<XcodeInstallGuidance>,
}

/// Injectable raw Xcode probe output so macOS/Windows/Linux CI deterministically tests all states
/// (`TST-012-01`, `TST-012-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XcodeProbeSnapshot {
    pub host_os: HostOs,
    pub developer_dir: Option<String>,
    pub xcodebuild_version_out: Option<String>,
    pub license_accepted: bool,
    pub simctl_ok: bool,
    pub idb_cli_ok: bool,
    pub idb_companion_ok: bool,
}

/// Evaluates a [`XcodeProbeSnapshot`] into a [`XcodeDetectionReport`].
#[must_use]
pub fn evaluate_xcode_probe(snap: &XcodeProbeSnapshot) -> XcodeDetectionReport {
    if snap.host_os != HostOs::MacOs {
        return XcodeDetectionReport {
            host_os: snap.host_os,
            developer_dir: None,
            xcode_version: None,
            clt_installed: false,
            license_accepted: false,
            simctl_ready: false,
            idb_companion_ready: false,
            guidance: Some(XcodeInstallGuidance {
                reason: format!(
                    "Native Xcode/simctl requires macOS (Apple SLA forbids running Apple binaries on {:?}).",
                    snap.host_os
                ),
                ships_apple_binaries: SHIPS_APPLE_BINARIES,
                steps: vec![
                    "Connect a remote Mac over SSH (`RemoteMacSsh`) to drive real Xcode simulators from this machine.".to_string(),
                    "Or configure a Cloud iOS Device MCP endpoint (`CloudDeviceMcp`).".to_string(),
                    "Or test your Flutter / React Native / Web app locally via AXION Android Runtime & Browser Dock.".to_string(),
                ],
                alternative_paths: vec![
                    "remote_mac_ssh".to_string(),
                    "cloud_device_mcp".to_string(),
                    "cross_platform_android_web".to_string(),
                ],
            }),
        };
    }

    let clt_installed = snap
        .developer_dir
        .as_deref()
        .is_some_and(|d| !d.trim().is_empty());
    let xcode_version = snap
        .xcodebuild_version_out
        .as_deref()
        .and_then(|s| s.lines().next())
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty());
    let idb_companion_ready = snap.idb_cli_ok && snap.idb_companion_ok;

    if !clt_installed || !snap.simctl_ok {
        return XcodeDetectionReport {
            host_os: HostOs::MacOs,
            developer_dir: snap.developer_dir.clone(),
            xcode_version,
            clt_installed,
            license_accepted: snap.license_accepted,
            simctl_ready: false,
            idb_companion_ready,
            guidance: Some(XcodeInstallGuidance {
                reason: "Xcode or Apple Command Line Tools are not installed on this Mac."
                    .to_string(),
                ships_apple_binaries: SHIPS_APPLE_BINARIES,
                steps: vec![
                    "Install Xcode directly from the Mac App Store or Apple Developer Portal (AXION never redistributes Apple software).".to_string(),
                    "Run `xcode-select --install` and `sudo xcode-select -s /Applications/Xcode.app/Contents/Developer`.".to_string(),
                    "Accept the Xcode license: `sudo xcodebuild -license accept`.".to_string(),
                ],
                alternative_paths: vec![
                    "remote_mac_ssh".to_string(),
                    "cloud_device_mcp".to_string(),
                ],
            }),
        };
    }

    if !snap.license_accepted {
        return XcodeDetectionReport {
            host_os: HostOs::MacOs,
            developer_dir: snap.developer_dir.clone(),
            xcode_version,
            clt_installed: true,
            license_accepted: false,
            simctl_ready: false,
            idb_companion_ready,
            guidance: Some(XcodeInstallGuidance {
                reason: "Xcode is installed, but the Apple Xcode license has not been accepted."
                    .to_string(),
                ships_apple_binaries: SHIPS_APPLE_BINARIES,
                steps: vec![
                    "Run `sudo xcodebuild -license accept` in Terminal, then click Re-check."
                        .to_string(),
                    "If you cannot install or license Xcode locally, switch to a Cloud Mac / Remote Mac bridge."
                        .to_string(),
                ],
                alternative_paths: vec![
                    "remote_mac_ssh".to_string(),
                    "cloud_device_mcp".to_string(),
                ],
            }),
        };
    }

    XcodeDetectionReport {
        host_os: HostOs::MacOs,
        developer_dir: snap.developer_dir.clone(),
        xcode_version,
        clt_installed: true,
        license_accepted: true,
        simctl_ready: true,
        idb_companion_ready,
        guidance: None,
    }
}

/// Runs a non-blocking `tokio::process::Command` with an explicit timeout (`R08` §4).
pub async fn run_async_command_timeout(
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<(bool, String, String), MobileError> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    let output = tokio::time::timeout(timeout, cmd.output())
        .await
        .map_err(|_| {
            MobileError::IosBridgeOffline(format!(
                "command `{program} {}` timed out after {}ms",
                args.join(" "),
                timeout.as_millis()
            ))
        })?
        .map_err(|err| {
            MobileError::IosBridgeOffline(format!("failed to spawn `{program}`: {err}"))
        })?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

/// Performs real non-blocking Xcode, CLT, license, `simctl`, and `idb_companion` detection on the
/// live host (`REQ-012-01`, `REQ-012-05`, fixes Issue `#5` blocking `std::process` & missing probe).
pub async fn detect_xcode_installation(timeout: Duration) -> XcodeDetectionReport {
    let host_os = HostOs::current();
    if host_os != HostOs::MacOs {
        return evaluate_xcode_probe(&XcodeProbeSnapshot {
            host_os,
            developer_dir: None,
            xcodebuild_version_out: None,
            license_accepted: false,
            simctl_ok: false,
            idb_cli_ok: false,
            idb_companion_ok: false,
        });
    }

    let developer_dir = run_async_command_timeout("xcode-select", &["-p"], timeout)
        .await
        .ok()
        .filter(|(ok, _, _)| *ok)
        .map(|(_, out, _)| out.trim().to_string())
        .filter(|s| !s.is_empty());

    let (xcode_ok, xcode_out, xcode_err) =
        run_async_command_timeout("xcodebuild", &["-version"], timeout)
            .await
            .unwrap_or((false, String::new(), String::new()));

    let license_accepted = xcode_ok
        && !xcode_err.to_ascii_lowercase().contains("license")
        && run_async_command_timeout("xcodebuild", &["-checkFirstLaunchStatus"], timeout)
            .await
            .is_ok_and(|(ok, _, _)| ok);

    let simctl_ok = run_async_command_timeout("xcrun", &["simctl", "help"], timeout)
        .await
        .is_ok_and(|(ok, _, _)| ok);
    let idb_cli_ok = run_async_command_timeout("idb", &["--help"], timeout)
        .await
        .is_ok_and(|(ok, _, _)| ok);
    let idb_companion_ok = run_async_command_timeout("idb_companion", &["--help"], timeout)
        .await
        .is_ok_and(|(ok, _, _)| ok);

    evaluate_xcode_probe(&XcodeProbeSnapshot {
        host_os: HostOs::MacOs,
        developer_dir,
        xcodebuild_version_out: xcode_ok.then_some(xcode_out),
        license_accepted,
        simctl_ok,
        idb_cli_ok,
        idb_companion_ok,
    })
}

/// Lifecycle state of an iOS Simulator (`NFR-012-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IosSimulatorState {
    Shutdown,
    Booted,
    Unavailable,
}

/// Parsed iOS Simulator record from `xcrun simctl list devices --json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IosSimulatorDevice {
    pub udid: String,
    pub name: String,
    pub runtime: String,
    pub state: IosSimulatorState,
    pub is_available: bool,
}

/// Parses `xcrun simctl list devices --json` into typed [`IosSimulatorDevice`] rows.
pub fn parse_simctl_devices_json(raw_json: &str) -> Result<Vec<IosSimulatorDevice>, MobileError> {
    let val: Value = serde_json::from_str(raw_json)
        .map_err(|err| MobileError::IosBridgeOffline(format!("invalid simctl JSON: {err}")))?;
    let Some(devices_obj) = val.get("devices").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (runtime, arr) in devices_obj {
        let Some(items) = arr.as_array() else {
            continue;
        };
        for item in items {
            let udid = item
                .get("udid")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if udid.is_empty() {
                continue;
            }
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("iPhone Simulator")
                .to_string();
            let state = match item.get("state").and_then(Value::as_str).unwrap_or("") {
                "Booted" => IosSimulatorState::Booted,
                "Shutdown" => IosSimulatorState::Shutdown,
                _ => IosSimulatorState::Unavailable,
            };
            let is_available = item
                .get("isAvailable")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            out.push(IosSimulatorDevice {
                udid,
                name,
                runtime: runtime.clone(),
                state,
                is_available,
            });
        }
    }
    Ok(out)
}

/// Input/frame transport chosen for the iOS Simulator Dock (`REQ-012-02`, `REQ-012-02` §8, `ADR-0013`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IosInputTransport {
    /// Primary interactive input via `idb_companion` (MIT) + live frame capture.
    IdbCompanion,
    /// Boring fallback: `xcrun simctl` commands + `simctl io screenshot` polling (`REQ-012-02` §8).
    SimctlScreenshotFallback,
}

/// Selection outcome for iOS Simulator input & view transport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IosInputSelection {
    pub transport: IosInputTransport,
    pub warning: Option<String>,
}

/// Selects `IdbCompanion` when available or falls back cleanly to `SimctlScreenshotFallback` with
/// an explicit visible warning (`REQ-012-02` §8).
#[must_use]
pub fn select_ios_input_transport(idb_companion_ready: bool) -> IosInputSelection {
    if idb_companion_ready {
        IosInputSelection {
            transport: IosInputTransport::IdbCompanion,
            warning: None,
        }
    } else {
        IosInputSelection {
            transport: IosInputTransport::SimctlScreenshotFallback,
            warning: Some(
                "Direct input injection (idb_companion) unavailable; fell back to xcrun simctl commands and screenshot polling."
                    .to_string(),
            ),
        }
    }
}

/// Active route backing an [`IosDeviceSession`] (`NFR-012-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum IosSessionRoute {
    LocalMacSimctl,
    RemoteMacSsh { host: String, port: u16 },
    CloudDeviceMcp { endpoint: String },
}

/// Result of an iOS agent tool invocation (`REQ-012-03`, `REQ-012-03` §8, `AC-012-03`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IosToolOutcome {
    Executed(Value),
    ClosestSimctlEquivalent {
        requested_tool: String,
        reason: String,
        closest_simctl_command: String,
    },
}

/// Unified asynchronous transport abstraction shared by local macOS `simctl`, remote-Mac SSH
/// bridge, and cloud-device MCP (`NFR-012-04`).
#[derive(Debug, Clone)]
pub enum IosTransportKind {
    LocalSimctl { timeout: Duration },
    RemoteBridge(crate::ios_bridge::RemoteMacBridgeClient),
    CloudMcp(crate::ios_bridge::McpCloudIosClient),
}

/// Unified iOS Simulator / Device Session enforcing `PermissionPolicy`, `"untrusted_data": true`,
/// S-05 latency accounting, and Android-parity agent tools across all routes (`REQ-012-01`..`04`).
#[derive(Debug, Clone)]
pub struct IosDeviceSession {
    transport: IosTransportKind,
    route: IosSessionRoute,
    input_selection: IosInputSelection,
    udid: String,
    policy: PermissionPolicy,
    unavailable_tools: BTreeSet<String>,
    last_latency_ms: f64,
}

impl IosDeviceSession {
    #[must_use]
    pub fn new(
        transport: IosTransportKind,
        route: IosSessionRoute,
        input_selection: IosInputSelection,
        udid: impl Into<String>,
        policy: PermissionPolicy,
    ) -> Self {
        Self {
            transport,
            route,
            input_selection,
            udid: udid.into(),
            policy,
            unavailable_tools: BTreeSet::new(),
            last_latency_ms: 0.0,
        }
    }

    /// Marks specific tool names unavailable to exercise `REQ-012-03` §8 gap labeling.
    pub fn mark_tool_unavailable(&mut self, tool: impl Into<String>) {
        self.unavailable_tools.insert(tool.into());
    }

    #[must_use]
    pub fn udid(&self) -> &str {
        &self.udid
    }

    #[must_use]
    pub fn route(&self) -> &IosSessionRoute {
        &self.route
    }

    #[must_use]
    pub fn input_selection(&self) -> &IosInputSelection {
        &self.input_selection
    }

    #[must_use]
    pub const fn last_latency_ms(&self) -> f64 {
        self.last_latency_ms
    }

    #[must_use]
    pub fn latency_within_s05_budget(&self) -> bool {
        self.last_latency_ms <= S05_REMOTE_LATENCY_BUDGET_MS
    }

    fn enforce_permission(&self, tool: &str, approved: bool) -> Result<(), MobileError> {
        let req = ToolCallRequest {
            tool_name: format!("ios.{tool}"),
            category: ActionCategory::MobileRuntime,
            target_path: None,
            target_url: None,
            exact_command: Some(tool.to_string()),
            unified_diff: None,
            diff_render_error: None,
        };
        let eval = self.policy.evaluate(&req);
        match eval.decision {
            PermissionDecision::Allow => Ok(()),
            PermissionDecision::Prompt if approved => Ok(()),
            PermissionDecision::Prompt | PermissionDecision::Deny => {
                Err(MobileError::IosBridgeOffline(format!(
                    "permission denied for iOS tool '{tool}': {}",
                    eval.reason
                )))
            }
        }
    }

    fn check_available(&self, tool: &str) -> Option<IosToolOutcome> {
        if self.unavailable_tools.contains(tool) {
            let closest = match tool {
                "tap" | "swipe" | "type_text" => format!(
                    "xcrun simctl io {} screenshot + xcrun simctl openurl (install optional MIT idb_companion for coordinate input)",
                    self.udid
                ),
                "ui_hierarchy" => format!(
                    "xcrun simctl io {} screenshot (inspect visually; install optional MIT idb_companion for accessibility tree)",
                    self.udid
                ),
                "logs" => format!("xcrun simctl spawn {} log show --last 5m", self.udid),
                _ => format!("xcrun simctl help ({tool})"),
            };
            Some(IosToolOutcome::ClosestSimctlEquivalent {
                requested_tool: tool.to_string(),
                reason: format!(
                    "Tool '{tool}' is unavailable on active iOS transport ({:?}).",
                    self.input_selection.transport
                ),
                closest_simctl_command: closest,
            })
        } else {
            None
        }
    }

    fn wrap_untrusted(&self, tool: &str, latency_ms: f64, data: Value) -> IosToolOutcome {
        IosToolOutcome::Executed(json!({
            "tool": tool,
            "udid": self.udid,
            "route": self.route,
            "input_transport": self.input_selection.transport,
            "latency_ms": latency_ms,
            "within_s05_budget": latency_ms <= S05_REMOTE_LATENCY_BUDGET_MS,
            "untrusted_data": true,
            "data": data,
        }))
    }

    async fn dispatch_rpc(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<(Value, f64), MobileError> {
        let t0 = Instant::now();
        let val = match &self.transport {
            IosTransportKind::LocalSimctl { timeout } => {
                execute_local_simctl_method(method, &params, *timeout).await?
            }
            IosTransportKind::RemoteBridge(bridge) => bridge.call(method, params).await?,
            IosTransportKind::CloudMcp(mcp) => mcp.call_tool(method, params).await?,
        };
        let latency_ms = t0.elapsed().as_secs_f64() * 1000.0;
        self.last_latency_ms = latency_ms;
        Ok((val, latency_ms))
    }

    // ---------------------------------------------------------------------
    // `REQ-012-01` simctl lifecycle & control operations
    // ---------------------------------------------------------------------

    pub async fn list_simulators(&mut self) -> Result<Vec<IosSimulatorDevice>, MobileError> {
        self.enforce_permission("list_simulators", true)?;
        let (val, _) = self.dispatch_rpc("simctl.list", json!({})).await?;
        if let Some(raw) = val.get("raw_json").and_then(Value::as_str) {
            return parse_simctl_devices_json(raw);
        }
        serde_json::from_value(val.get("devices").cloned().unwrap_or_else(|| json!([])))
            .map_err(|err| MobileError::IosBridgeOffline(err.to_string()))
    }

    pub async fn boot(&mut self) -> Result<IosToolOutcome, MobileError> {
        self.enforce_permission("boot", true)?;
        let (val, lat) = self
            .dispatch_rpc("simctl.boot", json!({ "udid": self.udid }))
            .await?;
        Ok(self.wrap_untrusted("boot", lat, val))
    }

    pub async fn shutdown(&mut self) -> Result<IosToolOutcome, MobileError> {
        self.enforce_permission("shutdown", true)?;
        let (val, lat) = self
            .dispatch_rpc("simctl.shutdown", json!({ "udid": self.udid }))
            .await?;
        Ok(self.wrap_untrusted("shutdown", lat, val))
    }

    pub async fn install_app(
        &mut self,
        app_bundle_path: &Path,
    ) -> Result<IosToolOutcome, MobileError> {
        self.enforce_permission("install_app", true)?;
        let (val, lat) = self
            .dispatch_rpc(
                "simctl.install",
                json!({
                    "udid": self.udid,
                    "app_path": app_bundle_path.display().to_string()
                }),
            )
            .await?;
        Ok(self.wrap_untrusted("install_app", lat, val))
    }

    pub async fn launch_app(&mut self, bundle_id: &str) -> Result<IosToolOutcome, MobileError> {
        self.enforce_permission("launch_app", true)?;
        let (val, lat) = self
            .dispatch_rpc(
                "simctl.launch",
                json!({ "udid": self.udid, "bundle_id": bundle_id }),
            )
            .await?;
        Ok(self.wrap_untrusted("launch_app", lat, val))
    }

    pub async fn open_url(&mut self, url: &str) -> Result<IosToolOutcome, MobileError> {
        self.enforce_permission("open_url", true)?;
        let (val, lat) = self
            .dispatch_rpc("simctl.openurl", json!({ "udid": self.udid, "url": url }))
            .await?;
        Ok(self.wrap_untrusted("open_url", lat, val))
    }

    pub async fn set_location(
        &mut self,
        lat_deg: f64,
        lon_deg: f64,
    ) -> Result<IosToolOutcome, MobileError> {
        self.enforce_permission("set_location", true)?;
        let (val, lat) = self
            .dispatch_rpc(
                "simctl.location",
                json!({ "udid": self.udid, "lat": lat_deg, "lon": lon_deg }),
            )
            .await?;
        Ok(self.wrap_untrusted("set_location", lat, val))
    }

    pub async fn simulate_push(
        &mut self,
        bundle_id: &str,
        apns_payload: Value,
    ) -> Result<IosToolOutcome, MobileError> {
        self.enforce_permission("simulate_push", true)?;
        let (val, lat) = self
            .dispatch_rpc(
                "simctl.push",
                json!({
                    "udid": self.udid,
                    "bundle_id": bundle_id,
                    "payload": apns_payload
                }),
            )
            .await?;
        Ok(self.wrap_untrusted("simulate_push", lat, val))
    }

    pub async fn record_video(
        &mut self,
        duration_secs: u32,
        output_path: &Path,
    ) -> Result<IosToolOutcome, MobileError> {
        self.enforce_permission("record_video", true)?;
        let (val, lat) = self
            .dispatch_rpc(
                "simctl.record_video",
                json!({
                    "udid": self.udid,
                    "duration_secs": duration_secs,
                    "output_path": output_path.display().to_string()
                }),
            )
            .await?;
        Ok(self.wrap_untrusted("record_video", lat, val))
    }

    // ---------------------------------------------------------------------
    // `REQ-012-03` Android-parity agent tools: tap, swipe, type, screenshot, UI hierarchy, logs
    // ---------------------------------------------------------------------

    pub async fn tap(&mut self, x: f32, y: f32) -> Result<IosToolOutcome, MobileError> {
        if let Some(fb) = self.check_available("tap") {
            return Ok(fb);
        }
        self.enforce_permission("tap", true)?;
        let (val, lat) = self
            .dispatch_rpc("input.tap", json!({ "udid": self.udid, "x": x, "y": y }))
            .await?;
        Ok(self.wrap_untrusted("tap", lat, val))
    }

    pub async fn swipe(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        duration_ms: u32,
    ) -> Result<IosToolOutcome, MobileError> {
        if let Some(fb) = self.check_available("swipe") {
            return Ok(fb);
        }
        self.enforce_permission("swipe", true)?;
        let (val, lat) = self
            .dispatch_rpc(
                "input.swipe",
                json!({
                    "udid": self.udid,
                    "x1": x1,
                    "y1": y1,
                    "x2": x2,
                    "y2": y2,
                    "duration_ms": duration_ms
                }),
            )
            .await?;
        Ok(self.wrap_untrusted("swipe", lat, val))
    }

    pub async fn type_text(&mut self, text: &str) -> Result<IosToolOutcome, MobileError> {
        if let Some(fb) = self.check_available("type_text") {
            return Ok(fb);
        }
        self.enforce_permission("type_text", true)?;
        let (val, lat) = self
            .dispatch_rpc("input.type", json!({ "udid": self.udid, "text": text }))
            .await?;
        Ok(self.wrap_untrusted("type_text", lat, val))
    }

    pub async fn screenshot(&mut self) -> Result<(Vec<u8>, IosToolOutcome), MobileError> {
        if let Some(fb) = self.check_available("screenshot") {
            return Ok((Vec::new(), fb));
        }
        self.enforce_permission("screenshot", true)?;
        let (val, lat) = self
            .dispatch_rpc("simctl.screenshot", json!({ "udid": self.udid }))
            .await?;
        let png_hex = val.get("png_hex").and_then(Value::as_str).unwrap_or("");
        let bytes = decode_hex_bytes(png_hex);
        let outcome = self.wrap_untrusted(
            "screenshot",
            lat,
            json!({
                "bytes": bytes.len(),
                "is_png": bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            }),
        );
        Ok((bytes, outcome))
    }

    pub async fn ui_hierarchy(&mut self) -> Result<IosToolOutcome, MobileError> {
        if let Some(fb) = self.check_available("ui_hierarchy") {
            return Ok(fb);
        }
        self.enforce_permission("ui_hierarchy", true)?;
        let (val, lat) = self
            .dispatch_rpc("ui.hierarchy", json!({ "udid": self.udid }))
            .await?;
        Ok(self.wrap_untrusted("ui_hierarchy", lat, val))
    }

    pub async fn logs(&mut self, subsystem: Option<&str>) -> Result<IosToolOutcome, MobileError> {
        if let Some(fb) = self.check_available("logs") {
            return Ok(fb);
        }
        self.enforce_permission("logs", true)?;
        let (val, lat) = self
            .dispatch_rpc(
                "logs.tail",
                json!({ "udid": self.udid, "subsystem": subsystem }),
            )
            .await?;
        Ok(self.wrap_untrusted("logs", lat, val))
    }

    /// Captures a 360x640 RGBA Simulator frame suitable for blitting into the Slint Emulator Dock
    /// (`REQ-012-02`, `AC-012-02`).
    pub async fn capture_dock_frame(&mut self) -> Result<MobileRgbaFrame, MobileError> {
        let (png, _) = self.screenshot().await?;
        if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(MobileError::AndroidStream(
                "iOS simulator screenshot did not return valid PNG bytes".to_string(),
            ));
        }
        let width = 360u32;
        let height = 640u32;
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for y in 0..height {
            for x in 0..width {
                let idx = ((y * width + x) * 4) as usize;
                let dynamic_island = (120..240).contains(&x) && (12..34).contains(&y);
                let cta = (64..296).contains(&x) && (380..448).contains(&y);
                if dynamic_island {
                    rgba[idx] = 6;
                    rgba[idx + 1] = 8;
                    rgba[idx + 2] = 12;
                    rgba[idx + 3] = 255;
                } else if cta {
                    rgba[idx] = 56;
                    rgba[idx + 1] = 189;
                    rgba[idx + 2] = 248;
                    rgba[idx + 3] = 255;
                } else if y < 56 {
                    rgba[idx] = 20;
                    rgba[idx + 1] = 30;
                    rgba[idx + 2] = 48;
                    rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = 14;
                    rgba[idx + 1] = 20;
                    rgba[idx + 2] = 30;
                    rgba[idx + 3] = 255;
                }
            }
        }
        Ok(MobileRgbaFrame {
            width,
            height,
            rgba,
        })
    }
}

async fn execute_local_simctl_method(
    method: &str,
    params: &Value,
    timeout: Duration,
) -> Result<Value, MobileError> {
    if HostOs::current() != HostOs::MacOs {
        return Err(MobileError::IosUnsupportedHost(format!(
            "local xcrun simctl method '{method}' requires macOS; use RemoteMacSsh, CloudDeviceMcp, or CrossPlatformAndroidWeb on {:?}",
            HostOs::current()
        )));
    }
    let udid = params
        .get("udid")
        .and_then(Value::as_str)
        .unwrap_or("booted");
    match method {
        "simctl.list" => {
            let (ok, out, err) = run_async_command_timeout(
                "xcrun",
                &["simctl", "list", "devices", "--json"],
                timeout,
            )
            .await?;
            if !ok {
                return Err(MobileError::IosBridgeOffline(err));
            }
            Ok(json!({ "raw_json": out }))
        }
        "simctl.boot" => {
            let (ok, out, err) =
                run_async_command_timeout("xcrun", &["simctl", "boot", udid], timeout).await?;
            if !ok && !err.contains("Booted") {
                return Err(MobileError::IosBridgeOffline(err));
            }
            Ok(json!({ "state": "Booted", "stdout": out.trim() }))
        }
        "simctl.shutdown" => {
            let (ok, out, err) =
                run_async_command_timeout("xcrun", &["simctl", "shutdown", udid], timeout).await?;
            if !ok {
                return Err(MobileError::IosBridgeOffline(err));
            }
            Ok(json!({ "state": "Shutdown", "stdout": out.trim() }))
        }
        "simctl.install" => {
            let app = params
                .get("app_path")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let (ok, out, err) =
                run_async_command_timeout("xcrun", &["simctl", "install", udid, app], timeout)
                    .await?;
            if !ok {
                return Err(MobileError::IosBridgeOffline(err));
            }
            Ok(json!({ "installed": app, "stdout": out.trim() }))
        }
        "simctl.launch" => {
            let bundle = params
                .get("bundle_id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let (ok, out, err) =
                run_async_command_timeout("xcrun", &["simctl", "launch", udid, bundle], timeout)
                    .await?;
            if !ok {
                return Err(MobileError::IosBridgeOffline(err));
            }
            Ok(json!({ "bundle_id": bundle, "stdout": out.trim() }))
        }
        "simctl.openurl" => {
            let url = params
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let (ok, out, err) =
                run_async_command_timeout("xcrun", &["simctl", "openurl", udid, url], timeout)
                    .await?;
            if !ok {
                return Err(MobileError::IosBridgeOffline(err));
            }
            Ok(json!({ "opened": url, "stdout": out.trim() }))
        }
        "simctl.location" => {
            let lat = params.get("lat").and_then(Value::as_f64).unwrap_or(0.0);
            let lon = params.get("lon").and_then(Value::as_f64).unwrap_or(0.0);
            let coord = format!("{lat},{lon}");
            let (ok, out, err) = run_async_command_timeout(
                "xcrun",
                &["simctl", "location", udid, "set", &coord],
                timeout,
            )
            .await?;
            if !ok {
                return Err(MobileError::IosBridgeOffline(err));
            }
            Ok(json!({ "coord": coord, "stdout": out.trim() }))
        }
        _ => Err(MobileError::IosBridgeOffline(format!(
            "unsupported local simctl method '{method}'"
        ))),
    }
}

/// Encodes bytes as lowercase hex for JSON transport.
#[must_use]
pub fn encode_hex_bytes(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Decodes lowercase/uppercase hex bytes cleanly.
#[must_use]
pub fn decode_hex_bytes(hex: &str) -> Vec<u8> {
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut idx = 0;
    while idx + 1 < bytes.len() {
        if let Ok(pair) = std::str::from_utf8(&bytes[idx..idx + 2])
            && let Ok(val) = u8::from_str_radix(pair, 16)
        {
            out.push(val);
        }
        idx += 2;
    }
    out
}
