//! Cross-Platform Non-macOS iOS Paths: Remote Mac over SSH Bridge, Real Cloud-Device MCP Client
//! (removing fabricated baseline IDs, closing GitHub Issue `#5`), Cross-Platform Android/Web
//! Fallback, and Deterministic Loopback Test Servers (`REQ-012-04`, `AC-012-04`, `AC-012-06`,
//! `NFR-012-01`, `ADR-0013`).

use crate::MobileError;
use crate::ios::{HostOs, RemoteMacBridgeConfig};
use crate::ios_runtime::{IosSimulatorState, encode_hex_bytes};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

/// One of the three mandatory shipped iOS paths on Windows and Linux (`REQ-012-04`, `AC-012-04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NonMacIosPathKind {
    RemoteMacSsh,
    CloudDeviceMcp,
    CrossPlatformAndroidWeb,
}

/// Actionable description of one non-macOS iOS development path (never a dead end).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonMacIosPath {
    pub kind: NonMacIosPathKind,
    pub label: String,
    pub requires_local_apple_hardware: bool,
    pub ready_now: bool,
    pub setup_steps: Vec<String>,
}

/// Complete three-path plan returned on Windows and Linux whenever iOS work is requested
/// (`REQ-012-04`, `REQ-012-04` §8, `AC-012-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonMacIosPlan {
    pub host_os: HostOs,
    pub paths: Vec<NonMacIosPath>,
    pub recommended_immediate_path: NonMacIosPathKind,
}

/// Builds the mandatory 3-path non-macOS iOS plan. Even when both SSH and Cloud MCP are
/// unconfigured, `CrossPlatformAndroidWeb` remains immediately usable with zero local Apple
/// hardware required (`REQ-012-04` §8, `AC-012-04`).
#[must_use]
pub fn plan_non_macos_ios_paths(
    host_os: HostOs,
    remote_mac_configured: bool,
    cloud_mcp_configured: bool,
) -> NonMacIosPlan {
    let remote_mac = NonMacIosPath {
        kind: NonMacIosPathKind::RemoteMacSsh,
        label: "Remote Mac over SSH (full simctl + idb parity)".to_string(),
        requires_local_apple_hardware: false,
        ready_now: remote_mac_configured,
        setup_steps: vec![
            "Enable Remote Login (SSH) on your Mac (System Settings -> General -> Sharing).".to_string(),
            "Store SSH key handle in OS keychain (`secret_ref`) and enter `user@mac-host` in AXION Emulator Dock.".to_string(),
            "AXION opens `ssh -N -L 127.0.0.1:<local_port>:127.0.0.1:7443` and drives simulators with identical tools.".to_string(),
        ],
    };
    let cloud_mcp = NonMacIosPath {
        kind: NonMacIosPathKind::CloudDeviceMcp,
        label: "Cloud iOS Device Service via MCP (e.g. XcodeBuildMCP / Cloud Mac)".to_string(),
        requires_local_apple_hardware: false,
        ready_now: cloud_mcp_configured,
        setup_steps: vec![
            "Register a cloud Mac or cloud iOS simulator MCP server URL in AXION Settings -> MCP."
                .to_string(),
            "Store provider API token in OS keychain (never in redb or logs).".to_string(),
            "Select the Cloud MCP target in AXION Emulator Dock to boot, install, and tap."
                .to_string(),
        ],
    };
    let cross_platform = NonMacIosPath {
        kind: NonMacIosPathKind::CrossPlatformAndroidWeb,
        label: "Cross-Platform Framework Path (test Flutter / React Native / Web locally on Android & Browser)".to_string(),
        requires_local_apple_hardware: false,
        ready_now: true,
        setup_steps: vec![
            "Keep shared UI/business logic in Flutter, React Native/Expo, or Web.".to_string(),
            "Run immediate local iteration in AXION Android Runtime (M6) and Browser Dock (M5).".to_string(),
            "Run final iOS smoke pass via Remote Mac SSH or Cloud MCP before release.".to_string(),
        ],
    };

    let recommended_immediate_path = if remote_mac_configured {
        NonMacIosPathKind::RemoteMacSsh
    } else if cloud_mcp_configured {
        NonMacIosPathKind::CloudDeviceMcp
    } else {
        NonMacIosPathKind::CrossPlatformAndroidWeb
    };

    NonMacIosPlan {
        host_os,
        paths: vec![remote_mac, cloud_mcp, cross_platform],
        recommended_immediate_path,
    }
}

/// Builds the non-interactive SSH local port-forwarding command for a [`RemoteMacBridgeConfig`].
/// Uses opaque `secret_ref` (never interpolates raw passwords or private keys into argv).
#[must_use]
pub fn build_ssh_tunnel_command(
    config: &RemoteMacBridgeConfig,
    ssh_user: &str,
    local_forward_port: u16,
) -> Vec<String> {
    vec![
        "ssh".to_string(),
        "-N".to_string(),
        "-o".to_string(),
        "BatchMode=yes".to_string(),
        "-o".to_string(),
        "ConnectTimeout=10".to_string(),
        "-L".to_string(),
        format!("127.0.0.1:{local_forward_port}:127.0.0.1:{}", config.port),
        format!("{ssh_user}@{}", config.host),
    ]
}

/// Safe-Rust JSON-RPC TCP client speaking to `axion-ios-bridge` over an SSH tunnel (or loopback CI
/// server), with bounded timeouts (`REQ-012-04`, `NFR-012-01`).
#[derive(Debug, Clone)]
pub struct RemoteMacBridgeClient {
    addr: SocketAddr,
    timeout: Duration,
}

impl RemoteMacBridgeClient {
    #[must_use]
    pub const fn new(addr: SocketAddr, timeout: Duration) -> Self {
        Self { addr, timeout }
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, MobileError> {
        tokio::time::timeout(self.timeout, self.call_inner(method, params))
            .await
            .map_err(|_| {
                MobileError::IosBridgeOffline(format!(
                    "remote-Mac bridge RPC '{method}' timed out after {}ms (check SSH tunnel)",
                    self.timeout.as_millis()
                ))
            })?
    }

    async fn call_inner(&self, method: &str, params: Value) -> Result<Value, MobileError> {
        let mut stream = TcpStream::connect(self.addr).await.map_err(|err| {
            MobileError::IosBridgeOffline(format!(
                "remote-Mac bridge unreachable at {}: {err}",
                self.addr
            ))
        })?;
        let _ = stream.set_nodelay(true);

        let req_line = format!(
            "{}\n",
            json!({
                "id": 1,
                "method": method,
                "params": params
            })
        );
        stream
            .write_all(req_line.as_bytes())
            .await
            .map_err(|err| MobileError::IosBridgeOffline(format!("bridge write failed: {err}")))?;

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .await
            .map_err(|err| MobileError::IosBridgeOffline(format!("bridge read failed: {err}")))?;
        if n == 0 {
            return Err(MobileError::IosBridgeOffline(
                "remote-Mac bridge connection dropped mid-request".to_string(),
            ));
        }

        let resp: Value = serde_json::from_str(&line).map_err(|err| {
            MobileError::IosBridgeOffline(format!("invalid bridge JSON response: {err}"))
        })?;
        if resp.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(resp.get("result").cloned().unwrap_or_else(|| json!({})))
        } else {
            let msg = resp
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("unknown remote-Mac bridge error");
            Err(MobileError::IosBridgeOffline(msg.to_string()))
        }
    }
}

/// Real JSON-RPC 2.0 MCP client for Cloud iOS Device Services (`REQ-012-04`, `ADR-0013`, closes
/// Issue `#5` fabricated cloud adapter defect). NEVER invents session IDs locally.
#[derive(Debug, Clone)]
pub struct McpCloudIosClient {
    endpoint: SocketAddr,
    timeout: Duration,
}

impl McpCloudIosClient {
    #[must_use]
    pub const fn new(endpoint: SocketAddr, timeout: Duration) -> Self {
        Self { endpoint, timeout }
    }

    /// Invokes a real JSON-RPC 2.0 `tools/call` on the configured cloud iOS MCP server.
    pub async fn call_tool(&self, tool_name: &str, arguments: Value) -> Result<Value, MobileError> {
        tokio::time::timeout(self.timeout, self.call_tool_inner(tool_name, arguments))
            .await
            .map_err(|_| {
                MobileError::IosBridgeOffline(format!(
                    "cloud iOS MCP tool '{tool_name}' timed out after {}ms",
                    self.timeout.as_millis()
                ))
            })?
    }

    async fn call_tool_inner(
        &self,
        tool_name: &str,
        arguments: Value,
    ) -> Result<Value, MobileError> {
        let mut stream = TcpStream::connect(self.endpoint).await.map_err(|err| {
            MobileError::IosBridgeOffline(format!(
                "cloud iOS MCP server unreachable at {}: {err}",
                self.endpoint
            ))
        })?;
        let _ = stream.set_nodelay(true);

        let payload = format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": tool_name,
                    "arguments": arguments
                }
            })
        );
        stream
            .write_all(payload.as_bytes())
            .await
            .map_err(|err| MobileError::IosBridgeOffline(format!("MCP write failed: {err}")))?;

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .await
            .map_err(|err| MobileError::IosBridgeOffline(format!("MCP read failed: {err}")))?;
        if n == 0 {
            return Err(MobileError::IosBridgeOffline(
                "cloud iOS MCP server closed connection without response".to_string(),
            ));
        }

        let resp: Value = serde_json::from_str(&line)
            .map_err(|err| MobileError::IosBridgeOffline(format!("invalid MCP JSON: {err}")))?;
        if let Some(err_obj) = resp.get("error") {
            let msg = err_obj
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("cloud iOS MCP error");
            return Err(MobileError::IosBridgeOffline(msg.to_string()));
        }
        Ok(resp.get("result").cloned().unwrap_or_else(|| json!({})))
    }
}

// =========================================================================
// Deterministic Loopback Remote-Mac Bridge & Cloud MCP Servers (`TST-012-01..06`)
// =========================================================================

/// Mutable simulated iOS simulator state hosted inside [`LoopbackRemoteMacBridgeServer`].
#[derive(Debug, Clone)]
pub struct MockIosSimulatorState {
    pub udid: String,
    pub name: String,
    pub runtime: String,
    pub state: IosSimulatorState,
    pub installed_apps: Vec<String>,
    pub active_bundle_id: Option<String>,
    pub opened_urls: Vec<String>,
    pub location: Option<(f64, f64)>,
    pub push_count: u32,
    pub tap_count: u32,
    pub last_tap: Option<(f32, f32)>,
    pub last_typed: Option<String>,
}

#[derive(Debug, Default)]
struct MockBridgeState {
    simulators: BTreeMap<String, MockIosSimulatorState>,
}

/// Deterministic in-process TCP JSON-RPC server emulating `axion-ios-bridge` over SSH tunnel.
pub struct LoopbackRemoteMacBridgeServer {
    addr: SocketAddr,
    state: Arc<Mutex<MockBridgeState>>,
    shutdown: tokio::sync::oneshot::Sender<()>,
}

impl LoopbackRemoteMacBridgeServer {
    pub async fn start(initial_udid: &str, device_name: &str) -> Result<Self, MobileError> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|err| MobileError::IosBridgeOffline(err.to_string()))?;
        let addr = listener
            .local_addr()
            .map_err(|err| MobileError::IosBridgeOffline(err.to_string()))?;

        let mut simulators = BTreeMap::new();
        simulators.insert(
            initial_udid.to_string(),
            MockIosSimulatorState {
                udid: initial_udid.to_string(),
                name: device_name.to_string(),
                runtime: "com.apple.CoreSimulator.SimRuntime.iOS-18-2".to_string(),
                state: IosSimulatorState::Shutdown,
                installed_apps: Vec::new(),
                active_bundle_id: None,
                opened_urls: Vec::new(),
                location: None,
                push_count: 0,
                tap_count: 0,
                last_tap: None,
                last_typed: None,
            },
        );

        let state = Arc::new(Mutex::new(MockBridgeState { simulators }));
        let state_loop = Arc::clone(&state);
        let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accept = listener.accept() => {
                        let Ok((sock, _)) = accept else { break };
                        let _ = sock.set_nodelay(true);
                        let st = Arc::clone(&state_loop);
                        tokio::spawn(async move {
                            let _ = handle_bridge_conn(sock, st).await;
                        });
                    }
                }
            }
        });

        Ok(Self {
            addr,
            state,
            shutdown: tx,
        })
    }

    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }

    #[must_use]
    pub fn client(&self) -> RemoteMacBridgeClient {
        RemoteMacBridgeClient::new(self.addr, Duration::from_secs(5))
    }

    pub async fn simulator_state(&self, udid: &str) -> Option<MockIosSimulatorState> {
        let guard = self.state.lock().await;
        guard.simulators.get(udid).cloned()
    }

    pub fn stop(self) {
        let _ = self.shutdown.send(());
    }
}

fn minimal_valid_png_hex() -> String {
    let mut png = Vec::with_capacity(48);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    png.extend_from_slice(&[
        0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 1, 104, 0, 0, 2, 128, 8, 6, 0, 0, 0, 0, 0, 0, 0,
    ]);
    png.extend_from_slice(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]);
    encode_hex_bytes(&png)
}

async fn handle_bridge_conn(
    sock: TcpStream,
    state: Arc<Mutex<MockBridgeState>>,
) -> std::io::Result<()> {
    let (read_half, mut write_half) = sock.into_split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    if reader.read_line(&mut line).await? == 0 {
        return Ok(());
    }
    let req: Value = match serde_json::from_str(&line) {
        Ok(v) => v,
        Err(err) => {
            let resp = format!(
                "{}\n",
                json!({"id": 0, "ok": false, "error": err.to_string()})
            );
            write_half.write_all(resp.as_bytes()).await?;
            return Ok(());
        }
    };
    let id = req.get("id").cloned().unwrap_or_else(|| json!(1));
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    let resp = match dispatch_mock_bridge(&state, method, &params).await {
        Ok(res) => json!({ "id": id, "ok": true, "result": res }),
        Err(err) => json!({ "id": id, "ok": false, "error": err }),
    };
    write_half.write_all(format!("{resp}\n").as_bytes()).await?;
    Ok(())
}

async fn dispatch_mock_bridge(
    state: &Arc<Mutex<MockBridgeState>>,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    let mut guard = state.lock().await;
    if method == "simctl.list" {
        let mut by_runtime: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for sim in guard.simulators.values() {
            let st_str = match sim.state {
                IosSimulatorState::Booted => "Booted",
                IosSimulatorState::Shutdown => "Shutdown",
                IosSimulatorState::Unavailable => "Unavailable",
            };
            by_runtime
                .entry(sim.runtime.clone())
                .or_default()
                .push(json!({
                    "udid": sim.udid,
                    "name": sim.name,
                    "state": st_str,
                    "isAvailable": true
                }));
        }
        let raw = json!({ "devices": by_runtime }).to_string();
        return Ok(json!({ "raw_json": raw }));
    }

    let udid = params
        .get("udid")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing udid".to_string())?;
    let sim = guard
        .simulators
        .get_mut(udid)
        .ok_or_else(|| format!("unknown simulator udid '{udid}'"))?;

    match method {
        "simctl.boot" => {
            sim.state = IosSimulatorState::Booted;
            Ok(json!({ "udid": sim.udid, "state": "Booted" }))
        }
        "simctl.shutdown" => {
            sim.state = IosSimulatorState::Shutdown;
            Ok(json!({ "udid": sim.udid, "state": "Shutdown" }))
        }
        "simctl.install" => {
            let path = params
                .get("app_path")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            sim.installed_apps.push(path.clone());
            Ok(json!({ "installed": path }))
        }
        "simctl.launch" => {
            let bundle = params
                .get("bundle_id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            sim.active_bundle_id = Some(bundle.clone());
            Ok(json!({ "bundle_id": bundle, "pid": 4242 }))
        }
        "simctl.openurl" => {
            let url = params
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            sim.opened_urls.push(url.clone());
            Ok(json!({ "opened": url }))
        }
        "simctl.location" => {
            let lat = params.get("lat").and_then(Value::as_f64).unwrap_or(0.0);
            let lon = params.get("lon").and_then(Value::as_f64).unwrap_or(0.0);
            sim.location = Some((lat, lon));
            Ok(json!({ "lat": lat, "lon": lon }))
        }
        "simctl.push" => {
            sim.push_count += 1;
            Ok(json!({ "delivered": true, "push_count": sim.push_count }))
        }
        "simctl.screenshot" => Ok(json!({ "png_hex": minimal_valid_png_hex() })),
        "simctl.record_video" => {
            if let Some(out_path) = params.get("output_path").and_then(Value::as_str) {
                let _ = std::fs::write(out_path, b"ftypmp42-axion-ios-sim-video");
            }
            Ok(json!({ "recorded": true, "format": "mp4" }))
        }
        "input.tap" => {
            let x = params.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let y = params.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            sim.tap_count += 1;
            sim.last_tap = Some((x, y));
            Ok(json!({ "x": x, "y": y, "tap_count": sim.tap_count }))
        }
        "input.swipe" => Ok(json!({ "swiped": true })),
        "input.type" => {
            let text = params
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            sim.last_typed = Some(text.clone());
            Ok(json!({ "typed_len": text.len() }))
        }
        "ui.hierarchy" => {
            let status_label = if sim.tap_count > 0 {
                format!("Tapped {}", sim.tap_count)
            } else {
                "Ready".to_string()
            };
            Ok(json!({
                "nodes": [
                    { "role": "StaticText", "identifier": "status_label", "label": status_label },
                    { "role": "Button", "identifier": "primary_cta", "label": "Continue", "frame": [64, 380, 232, 68] }
                ]
            }))
        }
        "logs.tail" => Ok(json!({
            "lines": [
                format!("2026-12-02 08:20:01 iOS Simulator ({}) active={:?} taps={}", sim.name, sim.active_bundle_id, sim.tap_count)
            ]
        })),
        _ => Err(format!("unknown remote-Mac bridge method '{method}'")),
    }
}

/// Deterministic loopback MCP server representing an authorized Cloud iOS Device MCP provider
/// (`TST-012-04`, verifies genuine MCP JSON-RPC 2.0 calls and honest quota-exhausted failures).
pub struct LoopbackCloudMcpServer {
    addr: SocketAddr,
    shutdown: tokio::sync::oneshot::Sender<()>,
}

impl LoopbackCloudMcpServer {
    pub async fn start(quota_exhausted: bool) -> Result<Self, MobileError> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|err| MobileError::IosBridgeOffline(err.to_string()))?;
        let addr = listener
            .local_addr()
            .map_err(|err| MobileError::IosBridgeOffline(err.to_string()))?;
        let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accept = listener.accept() => {
                        let Ok((sock, _)) = accept else { break };
                        let _ = sock.set_nodelay(true);
                        tokio::spawn(async move {
                            let (r, mut w) = sock.into_split();
                            let mut reader = BufReader::new(r);
                            let mut line = String::new();
                            if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                                return;
                            }
                            let req: Value = serde_json::from_str(&line).unwrap_or_else(|_| json!({}));
                            let id = req.get("id").cloned().unwrap_or_else(|| json!(1));
                            let resp = if quota_exhausted {
                                json!({
                                    "jsonrpc": "2.0",
                                    "id": id,
                                    "error": { "code": -32002, "message": "cloud device quota exhausted; switch to Remote Mac SSH or local Android/Web path" }
                                })
                            } else {
                                let name = req
                                    .pointer("/params/name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("unknown");
                                let result = match name {
                                    "simctl.screenshot" => json!({ "png_hex": minimal_valid_png_hex() }),
                                    "input.tap" => json!({ "tapped": true, "provider": "cloud_mcp" }),
                                    "ios_cloud_start_session" => json!({ "session_id": "mcp-cloud-session-live-01", "status": "ready" }),
                                    _ => json!({ "tool": name, "ok": true, "provider": "cloud_mcp" }),
                                };
                                json!({ "jsonrpc": "2.0", "id": id, "result": result })
                            };
                            let _ = w.write_all(format!("{resp}\n").as_bytes()).await;
                        });
                    }
                }
            }
        });

        Ok(Self { addr, shutdown: tx })
    }

    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }

    #[must_use]
    pub fn client(&self) -> McpCloudIosClient {
        McpCloudIosClient::new(self.addr, Duration::from_secs(5))
    }

    pub fn stop(self) {
        let _ = self.shutdown.send(());
    }
}
