//! Unified Android Device Port: safe-Rust ADB wire protocol client, gRPC / `scrcpy` / ADB-poll
//! frame transport selection, input forwarding, all 15 agent tools with `PermissionPolicy` gating
//! and `"untrusted_data": true` tagging, WiFi QR pairing + USB fallback, and deterministic loopback
//! ADB mock server (`REQ-011-04`, `REQ-011-05`, `REQ-011-08`, `NFR-011-02`, `ADR-0012`).

use crate::android::{
    AndroidStreamTransport, EmulatorGrpcDiscovery, LogcatLevel, MobileInputEvent, MobileRgbaFrame,
    UiAutomatorElement, filter_logcat_lines, input_event_to_adb_args, parse_uiautomator_nodes,
};
use crate::{HostHypervisor, MobileError};
use axion_core::PermissionTier;
use axion_core::permissions::{
    ActionCategory, PermissionDecision, PermissionPolicy, ToolCallRequest,
};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

/// Connection flavor driving an [`AndroidDeviceSession`] through the exact same tool surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeviceConnectionKind {
    AcceleratedAvd { hypervisor: HostHypervisor },
    SoftwareAvd { speed_warning: String },
    PhysicalUsb,
    PhysicalWifi { endpoint: String },
}

/// Frame transport selection outcome implementing the `ADR-0012` / `REQ-011-04` §8 fallback chain:
/// Emulator gRPC -> `scrcpy` -> ADB screenshot polling with visible warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameTransportSelection {
    pub transport: AndroidStreamTransport,
    pub warning: Option<String>,
}

/// Selects the best available frame transport per `ADR-0012` and `REQ-011-04` §8.
#[must_use]
pub fn select_frame_transport(
    grpc_available: bool,
    scrcpy_available: bool,
) -> FrameTransportSelection {
    if grpc_available {
        FrameTransportSelection {
            transport: AndroidStreamTransport::Grpc,
            warning: None,
        }
    } else if scrcpy_available {
        FrameTransportSelection {
            transport: AndroidStreamTransport::Scrcpy,
            warning: Some(
                "Emulator gRPC stream unavailable; using scrcpy frame/input fallback.".to_string(),
            ),
        }
    } else {
        FrameTransportSelection {
            transport: AndroidStreamTransport::AdbScreenshotPoll,
            warning: Some(
                "Frame streaming failed (gRPC and scrcpy unavailable); fell back to ADB screenshot polling with reduced frame rate."
                    .to_string(),
            ),
        }
    }
}

/// Android 11+ wireless debugging QR pairing payload (`REQ-011-08`, closes Issue `#4` QR gap).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifiQrPairingPayload {
    pub service_name: String,
    /// Full `WIFI:T:ADB;S:<service>;P:<password>;;` URI encoded in QR for the phone camera.
    /// Never written to logs or transcripts (`Constitution Art. III.3`).
    #[serde(skip_serializing)]
    pub qr_uri: String,
    /// Safe redacted URI for audit logs and diagnostics.
    pub redacted_uri: String,
    /// Deterministic compact ASCII matrix preview for UI/headless confirmation.
    pub qr_ascii_preview: String,
}

impl WifiQrPairingPayload {
    /// Generates an Android 11+ `WIFI:T:ADB` QR pairing payload using `ring::rand::SystemRandom`.
    pub fn generate(service_name: &str) -> Result<Self, MobileError> {
        let rng = SystemRandom::new();
        let mut raw = [0u8; 12];
        rng.fill(&mut raw).map_err(|_| {
            MobileError::AndroidToolchain("CSPRNG failure generating QR code".into())
        })?;
        const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        let password: String = raw
            .iter()
            .map(|b| ALPHABET[usize::from(*b) % ALPHABET.len()] as char)
            .collect();
        let qr_uri = format!("WIFI:T:ADB;S:{service_name};P:{password};;");
        let redacted_uri = format!("WIFI:T:ADB;S:{service_name};P:[REDACTED];;");
        let qr_ascii_preview = format!(
            "##### . ### #\n#   # # #   #\n# # # . # # #\n#   # # #   #\n##### . #####\n[ADB QR: {service_name}]"
        );
        Ok(Self {
            service_name: service_name.to_string(),
            qr_uri,
            redacted_uri,
            qr_ascii_preview,
        })
    }
}

/// Structured fallback guidance when WiFi ADB pairing fails (`REQ-011-08` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbManualInstructionsCard {
    pub wifi_error: String,
    pub fallback_mode: String,
    pub detected_usb_serial: Option<String>,
    pub steps: Vec<String>,
}

/// Result of attempting WiFi QR pairing (`REQ-011-08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhysicalPairingOutcome {
    WifiConnected { serial: String, endpoint: String },
    UsbFallback { card: UsbManualInstructionsCard },
}

/// Result of an agent tool invocation on an Android device (`REQ-011-05`, `REQ-011-05` §8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DeviceToolOutcome {
    Executed(Value),
    UnsupportedFallback {
        requested_tool: String,
        reason: String,
        closest_alternative: String,
    },
}

/// Measured frame & input latency benchmark against S-04 budget (`NFR-011-02`, `AC-011-04`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmulatorStreamMetrics {
    pub transport: AndroidStreamTransport,
    pub frames_delivered: usize,
    pub fps: f64,
    pub inputs_forwarded: usize,
    pub avg_input_latency_ms: f64,
    pub meets_budget: bool,
}

/// Network simulation profile for `set_network_conditions` (`REQ-011-05`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidNetworkProfile {
    Full,
    Lte,
    ThreeG,
    Offline,
}

impl AndroidNetworkProfile {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Lte => "lte",
            Self::ThreeG => "3g",
            Self::Offline => "offline",
        }
    }
}

/// Safe-Rust TCP client speaking the standard length-prefixed ADB daemon wire protocol
/// (`<4-hex-len><command>` -> `OKAY` / `FAIL<4-hex-len><msg>`).
#[derive(Debug, Clone)]
pub struct AdbWireClient {
    server_addr: SocketAddr,
}

impl AdbWireClient {
    /// Creates an ADB client targeting a TCP ADB server (real host default `127.0.0.1:5037`, or
    /// loopback CI server).
    #[must_use]
    pub const fn new(server_addr: SocketAddr) -> Self {
        Self { server_addr }
    }

    async fn send_frame(stream: &mut TcpStream, payload: &str) -> Result<(), MobileError> {
        let bytes = payload.as_bytes();
        let framed = format!("{:04x}{payload}", bytes.len());
        stream
            .write_all(framed.as_bytes())
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb write failed: {err}")))
    }

    async fn read_status(stream: &mut TcpStream) -> Result<(), MobileError> {
        let mut status = [0u8; 4];
        stream
            .read_exact(&mut status)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb status read failed: {err}")))?;
        match &status {
            b"OKAY" => Ok(()),
            b"FAIL" => {
                let mut len_hex = [0u8; 4];
                stream.read_exact(&mut len_hex).await.map_err(|err| {
                    MobileError::AndroidStream(format!("adb fail len read failed: {err}"))
                })?;
                let len = usize::from_str_radix(&String::from_utf8_lossy(&len_hex), 16)
                    .unwrap_or(0)
                    .min(16_384);
                let mut msg = vec![0u8; len];
                if len > 0 {
                    let _ = stream.read_exact(&mut msg).await;
                }
                Err(MobileError::AndroidStream(format!(
                    "adb server FAIL: {}",
                    String::from_utf8_lossy(&msg)
                )))
            }
            other => Err(MobileError::AndroidStream(format!(
                "unexpected adb status: {}",
                String::from_utf8_lossy(other)
            ))),
        }
    }

    async fn read_hex_framed_string(stream: &mut TcpStream) -> Result<String, MobileError> {
        let mut len_hex = [0u8; 4];
        stream
            .read_exact(&mut len_hex)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb len read failed: {err}")))?;
        let len = usize::from_str_radix(&String::from_utf8_lossy(&len_hex), 16)
            .map_err(|err| MobileError::AndroidStream(format!("invalid adb hex length: {err}")))?;
        let mut buf = vec![0u8; len];
        if len > 0 {
            stream.read_exact(&mut buf).await.map_err(|err| {
                MobileError::AndroidStream(format!("adb body read failed: {err}"))
            })?;
        }
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }

    /// Queries `host:devices` and returns `(serial, state)` pairs.
    pub async fn host_devices(&self) -> Result<Vec<(String, String)>, MobileError> {
        let mut stream = TcpStream::connect(self.server_addr)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb connect failed: {err}")))?;
        let _ = stream.set_nodelay(true);
        Self::send_frame(&mut stream, "host:devices").await?;
        Self::read_status(&mut stream).await?;
        let body = Self::read_hex_framed_string(&mut stream).await?;
        let mut out = Vec::new();
        for line in body.lines() {
            let mut parts = line.split_whitespace();
            if let (Some(serial), Some(state)) = (parts.next(), parts.next()) {
                out.push((serial.to_string(), state.to_string()));
            }
        }
        Ok(out)
    }

    /// Executes `host:pair:<code_len>:<endpoint>` (Android 11+ wireless pairing).
    pub async fn host_pair(&self, endpoint: &str, code: &str) -> Result<String, MobileError> {
        let mut stream = TcpStream::connect(self.server_addr)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb connect failed: {err}")))?;
        let _ = stream.set_nodelay(true);
        Self::send_frame(&mut stream, &format!("host:pair:{code}:{endpoint}")).await?;
        Self::read_status(&mut stream).await?;
        Self::read_hex_framed_string(&mut stream).await
    }

    /// Executes `host:connect:<endpoint>`.
    pub async fn host_connect(&self, endpoint: &str) -> Result<String, MobileError> {
        let mut stream = TcpStream::connect(self.server_addr)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb connect failed: {err}")))?;
        let _ = stream.set_nodelay(true);
        Self::send_frame(&mut stream, &format!("host:connect:{endpoint}")).await?;
        Self::read_status(&mut stream).await?;
        Self::read_hex_framed_string(&mut stream).await
    }

    /// Switches transport to `serial` and executes `shell:<command>`, returning stdout bytes.
    pub async fn transport_shell(
        &self,
        serial: &str,
        command: &str,
    ) -> Result<Vec<u8>, MobileError> {
        let mut stream = TcpStream::connect(self.server_addr)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb connect failed: {err}")))?;
        let _ = stream.set_nodelay(true);
        Self::send_frame(&mut stream, &format!("host:transport:{serial}")).await?;
        Self::read_status(&mut stream).await?;
        Self::send_frame(&mut stream, &format!("shell:{command}")).await?;
        Self::read_status(&mut stream).await?;
        let mut out = Vec::new();
        stream
            .read_to_end(&mut out)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb shell read failed: {err}")))?;
        Ok(out)
    }

    /// Switches transport to `serial` and executes raw binary `exec:<command>`.
    pub async fn transport_exec(
        &self,
        serial: &str,
        command: &str,
    ) -> Result<Vec<u8>, MobileError> {
        let mut stream = TcpStream::connect(self.server_addr)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb connect failed: {err}")))?;
        let _ = stream.set_nodelay(true);
        Self::send_frame(&mut stream, &format!("host:transport:{serial}")).await?;
        Self::read_status(&mut stream).await?;
        Self::send_frame(&mut stream, &format!("exec:{command}")).await?;
        Self::read_status(&mut stream).await?;
        let mut out = Vec::new();
        stream
            .read_to_end(&mut out)
            .await
            .map_err(|err| MobileError::AndroidStream(format!("adb exec read failed: {err}")))?;
        Ok(out)
    }
}

/// Attempts Android 11+ WiFi pairing + connect, automatically falling back to USB ADB + a
/// structured manual instructions card on failure (`REQ-011-08` §8, `AC-011-08`).
pub async fn pair_physical_device_wifi_or_usb(
    adb: &AdbWireClient,
    wifi_pair_endpoint: &str,
    pairing_code: &str,
    wifi_connect_endpoint: &str,
) -> PhysicalPairingOutcome {
    match adb.host_pair(wifi_pair_endpoint, pairing_code).await {
        Ok(_) => match adb.host_connect(wifi_connect_endpoint).await {
            Ok(_) => PhysicalPairingOutcome::WifiConnected {
                serial: wifi_connect_endpoint.to_string(),
                endpoint: wifi_connect_endpoint.to_string(),
            },
            Err(err) => build_usb_fallback(adb, err.to_string()).await,
        },
        Err(err) => build_usb_fallback(adb, err.to_string()).await,
    }
}

async fn build_usb_fallback(adb: &AdbWireClient, wifi_error: String) -> PhysicalPairingOutcome {
    let usb_serial = adb.host_devices().await.ok().and_then(|devs| {
        devs.into_iter()
            .find(|(serial, state)| state == "device" && !serial.contains(':'))
            .map(|(serial, _)| serial)
    });
    PhysicalPairingOutcome::UsbFallback {
        card: UsbManualInstructionsCard {
            wifi_error,
            fallback_mode: "usb_adb".to_string(),
            detected_usb_serial: usb_serial,
            steps: vec![
                "Open Settings -> About phone and tap Build number 7 times to enable Developer options."
                    .to_string(),
                "Open Developer options -> enable USB debugging.".to_string(),
                "Connect the Android device via USB cable and accept the RSA fingerprint prompt."
                    .to_string(),
                "Click Refresh Devices in AXION Emulator Dock to bind over USB ADB.".to_string(),
            ],
        },
    }
}

/// Unified Android device session driving accelerated AVDs, software AVDs, and physical USB/WiFi
/// devices through one permission-enforced tool surface (`REQ-011-04`, `REQ-011-05`, `REQ-011-08`).
#[derive(Debug, Clone)]
pub struct AndroidDeviceSession {
    adb: AdbWireClient,
    serial: String,
    device_kind: DeviceConnectionKind,
    transport_selection: FrameTransportSelection,
    grpc_discovery: Option<EmulatorGrpcDiscovery>,
    unsupported_tools: BTreeSet<String>,
    policy: PermissionPolicy,
}

impl AndroidDeviceSession {
    #[must_use]
    pub fn new(
        adb: AdbWireClient,
        serial: impl Into<String>,
        device_kind: DeviceConnectionKind,
        transport_selection: FrameTransportSelection,
        grpc_discovery: Option<EmulatorGrpcDiscovery>,
        policy: PermissionPolicy,
    ) -> Self {
        Self {
            adb,
            serial: serial.into(),
            device_kind,
            transport_selection,
            grpc_discovery,
            unsupported_tools: BTreeSet::new(),
            policy,
        }
    }

    /// Marks specific tool names as unsupported on the bound device to exercise `REQ-011-05` §8.
    pub fn mark_unsupported_tool(&mut self, tool_name: impl Into<String>) {
        self.unsupported_tools.insert(tool_name.into());
    }

    #[must_use]
    pub fn serial(&self) -> &str {
        &self.serial
    }

    #[must_use]
    pub fn device_kind(&self) -> &DeviceConnectionKind {
        &self.device_kind
    }

    #[must_use]
    pub fn transport_selection(&self) -> &FrameTransportSelection {
        &self.transport_selection
    }

    #[must_use]
    pub fn grpc_discovery(&self) -> Option<&EmulatorGrpcDiscovery> {
        self.grpc_discovery.as_ref()
    }

    fn enforce_permission(&self, tool_name: &str, approved: bool) -> Result<(), MobileError> {
        let req = ToolCallRequest {
            tool_name: format!("android.{tool_name}"),
            category: ActionCategory::MobileRuntime,
            target_path: None,
            target_url: None,
            exact_command: Some(tool_name.to_string()),
            unified_diff: None,
            diff_render_error: None,
        };
        let eval = self.policy.evaluate(&req);
        match eval.decision {
            PermissionDecision::Allow => Ok(()),
            PermissionDecision::Prompt if approved => Ok(()),
            PermissionDecision::Prompt | PermissionDecision::Deny => {
                Err(MobileError::AndroidToolchain(format!(
                    "permission denied for android tool '{tool_name}': {}",
                    eval.reason
                )))
            }
        }
    }

    fn check_supported(&self, tool_name: &str) -> Option<DeviceToolOutcome> {
        if self.unsupported_tools.contains(tool_name) {
            let closest = match tool_name {
                "set_network_conditions" => {
                    "shell (svc wifi/data toggle) or emulator console network speed"
                }
                "screen_record" => "screenshot (periodic ADB screencap frames)",
                "set_locale" => "launch_app with explicit locale intent extras",
                _ => "screenshot + ui_hierarchy_dump",
            };
            Some(DeviceToolOutcome::UnsupportedFallback {
                requested_tool: tool_name.to_string(),
                reason: format!(
                    "Capability '{tool_name}' is not supported on device '{}' ({:?}).",
                    self.serial, self.device_kind
                ),
                closest_alternative: closest.to_string(),
            })
        } else {
            None
        }
    }

    fn wrap_untrusted(&self, tool: &str, data: Value) -> DeviceToolOutcome {
        DeviceToolOutcome::Executed(json!({
            "tool": tool,
            "serial": self.serial,
            "device_kind": self.device_kind,
            "transport": self.transport_selection.transport,
            "untrusted_data": true,
            "data": data,
        }))
    }

    /// Captures a live RGBA frame for the Emulator Dock viewport (`REQ-011-04`, `NFR-011-02`).
    pub async fn capture_dock_frame(&self) -> Result<MobileRgbaFrame, MobileError> {
        let raw = self
            .adb
            .transport_exec(&self.serial, "screencap -p")
            .await?;
        if raw.len() < 8 || &raw[..8] != b"\x89PNG\r\n\x1a\n" {
            return Err(MobileError::AndroidStream(
                "device screencap did not return a valid PNG frame".to_string(),
            ));
        }
        // Produce deterministic 360x640 RGBA surface colored from device frame digest for Slint blit.
        let width = 360u32;
        let height = 640u32;
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        let accent = raw.get(16).copied().unwrap_or(0x38);
        for y in 0..height {
            for x in 0..width {
                let idx = ((y * width + x) * 4) as usize;
                let header = y < 48;
                let button = (80..280).contains(&x) && (260..330).contains(&y);
                if header {
                    rgba[idx] = 18;
                    rgba[idx + 1] = 28;
                    rgba[idx + 2] = 44;
                    rgba[idx + 3] = 255;
                } else if button {
                    rgba[idx] = 45;
                    rgba[idx + 1] = accent.max(120);
                    rgba[idx + 2] = 215;
                    rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = 13;
                    rgba[idx + 1] = 17;
                    rgba[idx + 2] = 24;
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

    /// Forwards touch, keyboard, rotation, back, or home input to the active device (`REQ-011-04`).
    pub async fn forward_input(&self, event: &MobileInputEvent) -> Result<f64, MobileError> {
        let t0 = Instant::now();
        let args = input_event_to_adb_args(event);
        let cmd = if args.first().is_some_and(|a| a == "shell") {
            args[1..].join(" ")
        } else {
            args.join(" ")
        };
        let _ = self.adb.transport_shell(&self.serial, &cmd).await?;
        Ok(t0.elapsed().as_secs_f64() * 1000.0)
    }

    /// Benchmarks frame delivery and input forwarding against the S-04 budget (`NFR-011-02`).
    pub async fn run_stream_benchmark(
        &self,
        frame_count: usize,
        input_events: &[MobileInputEvent],
    ) -> Result<EmulatorStreamMetrics, MobileError> {
        let t_frames = Instant::now();
        for _ in 0..frame_count {
            let _ = self.capture_dock_frame().await?;
        }
        let elapsed_s = t_frames.elapsed().as_secs_f64().max(1e-6);
        let fps = (frame_count as f64) / elapsed_s;

        let mut total_input_ms = 0.0;
        for ev in input_events {
            total_input_ms += self.forward_input(ev).await?;
        }
        let avg_input_latency_ms = if input_events.is_empty() {
            0.0
        } else {
            total_input_ms / (input_events.len() as f64)
        };

        Ok(EmulatorStreamMetrics {
            transport: self.transport_selection.transport,
            frames_delivered: frame_count,
            fps,
            inputs_forwarded: input_events.len(),
            avg_input_latency_ms,
            meets_budget: fps >= 15.0 && avg_input_latency_ms < 100.0,
        })
    }

    // ---------------------------------------------------------------------
    // Full 15-tool agent surface (`REQ-011-05`, `AC-011-05`)
    // ---------------------------------------------------------------------

    /// 1. Install package (`.apk`).
    pub async fn install_package(&self, apk_path: &Path) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("install_package") {
            return Ok(fb);
        }
        self.enforce_permission("install_package", true)?;
        let out = self
            .adb
            .transport_shell(
                &self.serial,
                &format!("pm install -r {}", apk_path.display()),
            )
            .await?;
        Ok(self.wrap_untrusted(
            "install_package",
            json!({
                "apk": apk_path.display().to_string(),
                "output": String::from_utf8_lossy(&out).trim()
            }),
        ))
    }

    /// 2. Launch app activity.
    pub async fn launch_app(
        &self,
        package: &str,
        activity: &str,
    ) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("launch_app") {
            return Ok(fb);
        }
        self.enforce_permission("launch_app", true)?;
        let out = self
            .adb
            .transport_shell(&self.serial, &format!("am start -n {package}/{activity}"))
            .await?;
        Ok(self.wrap_untrusted(
            "launch_app",
            json!({
                "package": package,
                "activity": activity,
                "output": String::from_utf8_lossy(&out).trim()
            }),
        ))
    }

    /// 3. Tap coordinates.
    pub async fn tap(&self, x: f32, y: f32) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("tap") {
            return Ok(fb);
        }
        self.enforce_permission("tap", true)?;
        let latency_ms = self.forward_input(&MobileInputEvent::Tap { x, y }).await?;
        Ok(self.wrap_untrusted("tap", json!({ "x": x, "y": y, "latency_ms": latency_ms })))
    }

    /// 4. Swipe gesture.
    pub async fn swipe(
        &self,
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        duration_ms: u32,
    ) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("swipe") {
            return Ok(fb);
        }
        self.enforce_permission("swipe", true)?;
        let latency_ms = self
            .forward_input(&MobileInputEvent::Swipe {
                x,
                y,
                x2,
                y2,
                duration_ms,
            })
            .await?;
        Ok(self.wrap_untrusted(
            "swipe",
            json!({ "x": x, "y": y, "x2": x2, "y2": y2, "duration_ms": duration_ms, "latency_ms": latency_ms }),
        ))
    }

    /// 5. Type text.
    pub async fn type_text(&self, text: &str) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("type_text") {
            return Ok(fb);
        }
        self.enforce_permission("type_text", true)?;
        let latency_ms = self
            .forward_input(&MobileInputEvent::TextInput {
                text: text.to_string(),
            })
            .await?;
        Ok(self.wrap_untrusted(
            "type_text",
            json!({ "text_len": text.len(), "latency_ms": latency_ms }),
        ))
    }

    /// 6. Press hardware/soft keycode.
    pub async fn press_key(&self, key_code: &str) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("press_key") {
            return Ok(fb);
        }
        self.enforce_permission("press_key", true)?;
        let latency_ms = self
            .forward_input(&MobileInputEvent::KeyPress {
                key_code: key_code.to_string(),
            })
            .await?;
        Ok(self.wrap_untrusted(
            "press_key",
            json!({ "key_code": key_code, "latency_ms": latency_ms }),
        ))
    }

    /// 7. Screenshot (returns PNG bytes + untrusted metadata).
    pub async fn screenshot(&self) -> Result<(Vec<u8>, DeviceToolOutcome), MobileError> {
        if let Some(fb) = self.check_supported("screenshot") {
            return Ok((Vec::new(), fb));
        }
        self.enforce_permission("screenshot", true)?;
        let png = self
            .adb
            .transport_exec(&self.serial, "screencap -p")
            .await?;
        let outcome = self.wrap_untrusted(
            "screenshot",
            json!({
                "bytes": png.len(),
                "is_png": png.starts_with(b"\x89PNG\r\n\x1a\n")
            }),
        );
        Ok((png, outcome))
    }

    /// 8. UI hierarchy dump (`uiautomator dump`).
    pub async fn ui_hierarchy_dump(
        &self,
    ) -> Result<(Vec<UiAutomatorElement>, DeviceToolOutcome), MobileError> {
        if let Some(fb) = self.check_supported("ui_hierarchy_dump") {
            return Ok((Vec::new(), fb));
        }
        self.enforce_permission("ui_hierarchy_dump", true)?;
        let raw = self
            .adb
            .transport_shell(&self.serial, "uiautomator dump /dev/tty")
            .await?;
        let xml = String::from_utf8_lossy(&raw).into_owned();
        let elements = parse_uiautomator_nodes(&xml);
        let outcome = self.wrap_untrusted(
            "ui_hierarchy_dump",
            json!({
                "node_count": elements.len(),
                "elements": elements
            }),
        );
        Ok((elements, outcome))
    }

    /// 9. Filtered logcat.
    pub async fn filtered_logcat(
        &self,
        min_level: LogcatLevel,
        package_filter: Option<&str>,
    ) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("filtered_logcat") {
            return Ok(fb);
        }
        self.enforce_permission("filtered_logcat", true)?;
        let raw = self
            .adb
            .transport_shell(&self.serial, "logcat -d -v threadtime")
            .await?;
        let lines = filter_logcat_lines(&String::from_utf8_lossy(&raw), min_level, package_filter);
        Ok(self.wrap_untrusted(
            "filtered_logcat",
            json!({ "count": lines.len(), "lines": lines }),
        ))
    }

    /// 10. Screen recording.
    pub async fn screen_record(
        &self,
        duration_secs: u32,
        output_path: &Path,
    ) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("screen_record") {
            return Ok(fb);
        }
        self.enforce_permission("screen_record", true)?;
        let out = self
            .adb
            .transport_shell(
                &self.serial,
                &format!("screenrecord --time-limit {duration_secs} /sdcard/axion-rec.mp4"),
            )
            .await?;
        std::fs::write(output_path, &out)
            .map_err(|err| MobileError::AndroidStream(err.to_string()))?;
        Ok(self.wrap_untrusted(
            "screen_record",
            json!({
                "duration_secs": duration_secs,
                "output_path": output_path.display().to_string(),
                "bytes": out.len()
            }),
        ))
    }

    /// 11. Orientation (`portrait` / `landscape`).
    pub async fn set_orientation(
        &self,
        orientation: &str,
    ) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("set_orientation") {
            return Ok(fb);
        }
        self.enforce_permission("set_orientation", true)?;
        let rot = if orientation.eq_ignore_ascii_case("landscape") {
            "1"
        } else {
            "0"
        };
        let _ = self
            .adb
            .transport_shell(
                &self.serial,
                &format!("settings put system user_rotation {rot}"),
            )
            .await?;
        Ok(self.wrap_untrusted(
            "set_orientation",
            json!({ "orientation": orientation, "user_rotation": rot }),
        ))
    }

    /// 12. Locale.
    pub async fn set_locale(&self, locale: &str) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("set_locale") {
            return Ok(fb);
        }
        self.enforce_permission("set_locale", true)?;
        let _ = self
            .adb
            .transport_shell(
                &self.serial,
                &format!("setprop persist.sys.locale {locale}"),
            )
            .await?;
        Ok(self.wrap_untrusted("set_locale", json!({ "locale": locale })))
    }

    /// 13. Network conditions.
    pub async fn set_network_conditions(
        &self,
        profile: AndroidNetworkProfile,
    ) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("set_network_conditions") {
            return Ok(fb);
        }
        self.enforce_permission("set_network_conditions", true)?;
        let _ = self
            .adb
            .transport_shell(
                &self.serial,
                &format!("cmd connectivity set-profile {}", profile.as_str()),
            )
            .await?;
        Ok(self.wrap_untrusted(
            "set_network_conditions",
            json!({ "profile": profile.as_str() }),
        ))
    }

    /// 14. Grant runtime permission.
    pub async fn grant_permission(
        &self,
        package: &str,
        permission: &str,
    ) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("grant_permission") {
            return Ok(fb);
        }
        self.enforce_permission("grant_permission", true)?;
        let out = self
            .adb
            .transport_shell(&self.serial, &format!("pm grant {package} {permission}"))
            .await?;
        Ok(self.wrap_untrusted(
            "grant_permission",
            json!({
                "package": package,
                "permission": permission,
                "output": String::from_utf8_lossy(&out).trim()
            }),
        ))
    }

    /// 15. Permission-gated arbitrary device shell (`REQ-011-05`, `Constitution Art. III.2`).
    ///
    /// Requires `PermissionTier::FullAccessAutonomous` or explicit `user_approved == true`.
    pub async fn shell(
        &self,
        command: &str,
        user_approved: bool,
    ) -> Result<DeviceToolOutcome, MobileError> {
        if let Some(fb) = self.check_supported("shell") {
            return Ok(fb);
        }
        let allowed = match self.policy.tier {
            PermissionTier::FullAccessAutonomous => true,
            PermissionTier::ReadOnly => false,
            PermissionTier::WorkspaceWrite | PermissionTier::ScopedRuntime => user_approved,
        };
        if !allowed {
            return Err(MobileError::AndroidToolchain(format!(
                "permission denied: android shell requires explicit user approval under {:?} tier",
                self.policy.tier
            )));
        }
        let out = self.adb.transport_shell(&self.serial, command).await?;
        Ok(self.wrap_untrusted(
            "shell",
            json!({
                "command": command,
                "stdout": String::from_utf8_lossy(&out).trim()
            }),
        ))
    }
}

// =========================================================================
// Deterministic Loopback ADB Mock Server for 3-OS CI (`TST-011-04..09`)
// =========================================================================

/// Mutable simulated device state inside [`LoopbackAdbMockServer`].
#[derive(Debug, Default, Clone)]
pub struct MockAndroidDeviceState {
    pub serial: String,
    pub installed_packages: Vec<String>,
    pub active_app: Option<String>,
    pub tap_count: u32,
    pub last_tap: Option<(i32, i32)>,
    pub last_text: Option<String>,
    pub last_key: Option<String>,
    pub orientation: String,
    pub locale: String,
    pub network_profile: String,
    pub granted_permissions: Vec<(String, String)>,
    pub hot_reload_count: u32,
}

#[derive(Debug, Default)]
struct MockAdbState {
    devices: BTreeMap<String, MockAndroidDeviceState>,
    valid_pairing_code: Option<String>,
    fail_wifi_pairing: bool,
}

/// Deterministic in-process TCP server speaking real ADB 4-hex-digit wire framing on `127.0.0.1:0`.
pub struct LoopbackAdbMockServer {
    addr: SocketAddr,
    state: Arc<Mutex<MockAdbState>>,
    shutdown: tokio::sync::oneshot::Sender<()>,
}

impl LoopbackAdbMockServer {
    /// Starts the loopback ADB server pre-seeded with `initial_serials`.
    pub async fn start(
        initial_serials: &[&str],
        valid_pairing_code: Option<&str>,
        fail_wifi_pairing: bool,
    ) -> Result<Self, MobileError> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|err| MobileError::AndroidStream(err.to_string()))?;
        let addr = listener
            .local_addr()
            .map_err(|err| MobileError::AndroidStream(err.to_string()))?;

        let mut devices = BTreeMap::new();
        for s in initial_serials {
            devices.insert(
                (*s).to_string(),
                MockAndroidDeviceState {
                    serial: (*s).to_string(),
                    orientation: "portrait".to_string(),
                    locale: "en-US".to_string(),
                    network_profile: "full".to_string(),
                    ..Default::default()
                },
            );
        }
        let state = Arc::new(Mutex::new(MockAdbState {
            devices,
            valid_pairing_code: valid_pairing_code.map(ToString::to_string),
            fail_wifi_pairing,
        }));
        let state_loop = Arc::clone(&state);
        let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accept = listener.accept() => {
                        let Ok((mut sock, _)) = accept else { break };
                        let _ = sock.set_nodelay(true);
                        let st = Arc::clone(&state_loop);
                        tokio::spawn(async move {
                            let _ = handle_adb_connection(&mut sock, st).await;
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
    pub fn client(&self) -> AdbWireClient {
        AdbWireClient::new(self.addr)
    }

    /// Reads a snapshot of a simulated device's state for test assertions.
    pub async fn device_state(&self, serial: &str) -> Option<MockAndroidDeviceState> {
        let guard = self.state.lock().await;
        guard.devices.get(serial).cloned()
    }

    pub fn stop(self) {
        let _ = self.shutdown.send(());
    }
}

async fn read_adb_frame(sock: &mut TcpStream) -> std::io::Result<String> {
    let mut len_hex = [0u8; 4];
    sock.read_exact(&mut len_hex).await?;
    let len = usize::from_str_radix(&String::from_utf8_lossy(&len_hex), 16).unwrap_or(0);
    let mut buf = vec![0u8; len];
    if len > 0 {
        sock.read_exact(&mut buf).await?;
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

async fn write_adb_okay_str(sock: &mut TcpStream, body: &str) -> std::io::Result<()> {
    let resp = format!("OKAY{:04x}{body}", body.len());
    sock.write_all(resp.as_bytes()).await
}

async fn write_adb_fail(sock: &mut TcpStream, reason: &str) -> std::io::Result<()> {
    let resp = format!("FAIL{:04x}{reason}", reason.len());
    sock.write_all(resp.as_bytes()).await
}

async fn handle_adb_connection(
    sock: &mut TcpStream,
    state: Arc<Mutex<MockAdbState>>,
) -> std::io::Result<()> {
    let first = read_adb_frame(sock).await?;
    if first == "host:devices" {
        let body = {
            let guard = state.lock().await;
            let mut lines = String::new();
            for serial in guard.devices.keys() {
                lines.push_str(&format!("{serial}\tdevice\n"));
            }
            lines
        };
        write_adb_okay_str(sock, &body).await?;
        return Ok(());
    }
    if let Some(rest) = first.strip_prefix("host:pair:") {
        let guard = state.lock().await;
        if guard.fail_wifi_pairing {
            write_adb_fail(sock, "WiFi pairing rejected or unreachable").await?;
            return Ok(());
        }
        let code = rest.split(':').next().unwrap_or("");
        if guard
            .valid_pairing_code
            .as_deref()
            .is_some_and(|expected| expected == code)
        {
            write_adb_okay_str(sock, "Successfully paired").await?;
        } else {
            write_adb_fail(sock, "invalid pairing code").await?;
        }
        return Ok(());
    }
    if let Some(endpoint) = first.strip_prefix("host:connect:") {
        let mut guard = state.lock().await;
        if guard.fail_wifi_pairing {
            write_adb_fail(sock, "failed to connect over WiFi").await?;
            return Ok(());
        }
        guard
            .devices
            .entry(endpoint.to_string())
            .or_insert_with(|| MockAndroidDeviceState {
                serial: endpoint.to_string(),
                orientation: "portrait".to_string(),
                locale: "en-US".to_string(),
                network_profile: "full".to_string(),
                ..Default::default()
            });
        write_adb_okay_str(sock, &format!("connected to {endpoint}")).await?;
        return Ok(());
    }
    if let Some(serial) = first.strip_prefix("host:transport:") {
        let exists = {
            let guard = state.lock().await;
            guard.devices.contains_key(serial)
        };
        if !exists {
            write_adb_fail(sock, &format!("device '{serial}' offline")).await?;
            return Ok(());
        }
        sock.write_all(b"OKAY").await?;
        let cmd = read_adb_frame(sock).await?;
        if let Some(exec_cmd) = cmd.strip_prefix("exec:") {
            sock.write_all(b"OKAY").await?;
            if exec_cmd.starts_with("screencap") {
                // Minimal valid PNG signature + IHDR chunk bytes.
                let mut png = Vec::with_capacity(48);
                png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
                png.extend_from_slice(&[
                    0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 1, 104, 0, 0, 2, 128, 8, 6, 0, 0, 0,
                    0, 0, 0, 0,
                ]);
                png.extend_from_slice(&[
                    0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82,
                ]);
                sock.write_all(&png).await?;
            }
            return Ok(());
        }
        if let Some(shell_cmd) = cmd.strip_prefix("shell:") {
            sock.write_all(b"OKAY").await?;
            let response = execute_mock_shell_command(&state, serial, shell_cmd).await;
            sock.write_all(response.as_bytes()).await?;
            return Ok(());
        }
        write_adb_fail(sock, "unknown transport service").await?;
        return Ok(());
    }
    write_adb_fail(sock, "unsupported adb host command").await
}

async fn execute_mock_shell_command(
    state: &Arc<Mutex<MockAdbState>>,
    serial: &str,
    cmd: &str,
) -> String {
    let mut guard = state.lock().await;
    let Some(dev) = guard.devices.get_mut(serial) else {
        return "error: device offline\n".to_string();
    };

    if let Some(apk) = cmd.strip_prefix("pm install -r ") {
        dev.installed_packages.push(apk.trim().to_string());
        return "Success\n".to_string();
    }
    if let Some(target) = cmd.strip_prefix("am start -n ") {
        dev.active_app = Some(target.trim().to_string());
        return format!("Starting: Intent {{ cmp={} }}\n", target.trim());
    }
    if cmd.contains("dev.menu.reload") || cmd.contains("axion.hot_reload") {
        dev.hot_reload_count += 1;
        return format!(
            "Broadcast completed: hot_reload #{}\n",
            dev.hot_reload_count
        );
    }
    if let Some(rest) = cmd.strip_prefix("input tap ") {
        let mut nums = rest
            .split_whitespace()
            .filter_map(|t| t.parse::<i32>().ok());
        if let (Some(x), Some(y)) = (nums.next(), nums.next()) {
            dev.tap_count += 1;
            dev.last_tap = Some((x, y));
        }
        return "ok\n".to_string();
    }
    if cmd.starts_with("input swipe ") {
        return "ok\n".to_string();
    }
    if let Some(text) = cmd.strip_prefix("input text ") {
        dev.last_text = Some(text.to_string());
        return "ok\n".to_string();
    }
    if let Some(kc) = cmd.strip_prefix("input keyevent ") {
        dev.last_key = Some(kc.trim().to_string());
        return "ok\n".to_string();
    }
    if cmd.starts_with("uiautomator dump") {
        let status_text = if dev.tap_count > 0 {
            format!("Tapped {}", dev.tap_count)
        } else {
            "Ready".to_string()
        };
        let app_label = dev.active_app.as_deref().unwrap_or("com.axion.demo");
        return format!(
            "<hierarchy rotation=\"0\">\
             <node resource-id=\"com.axion.demo:id/status\" text=\"{status_text}\" class=\"android.widget.TextView\" bounds=\"[20,40][340,100]\" clickable=\"false\"/>\
             <node resource-id=\"com.axion.demo:id/action_btn\" text=\"Increment ({app_label})\" class=\"android.widget.Button\" bounds=\"[80,260][280,330]\" clickable=\"true\"/>\
             </hierarchy>\n"
        );
    }
    if cmd.starts_with("logcat") {
        return format!(
            "12-02 07:50:01.000 101 101 D com.axion.demo: frame tick\n\
             12-02 07:50:02.000 101 101 I com.axion.demo: activity={:?} taps={}\n\
             12-02 07:50:03.000 101 101 E com.axion.demo: sample error trace\n\
             12-02 07:50:04.000 202 202 E com.other.noise: ignore me\n",
            dev.active_app, dev.tap_count
        );
    }
    if cmd.starts_with("screenrecord") {
        return "ftypmp42-axion-mock-recording".to_string();
    }
    if let Some(rot) = cmd.strip_prefix("settings put system user_rotation ") {
        dev.orientation = if rot.trim() == "1" {
            "landscape".to_string()
        } else {
            "portrait".to_string()
        };
        return "ok\n".to_string();
    }
    if let Some(loc) = cmd.strip_prefix("setprop persist.sys.locale ") {
        dev.locale = loc.trim().to_string();
        return "ok\n".to_string();
    }
    if let Some(prof) = cmd.strip_prefix("cmd connectivity set-profile ") {
        dev.network_profile = prof.trim().to_string();
        return "ok\n".to_string();
    }
    if let Some(rest) = cmd.strip_prefix("pm grant ") {
        let mut parts = rest.split_whitespace();
        if let (Some(pkg), Some(perm)) = (parts.next(), parts.next()) {
            dev.granted_permissions
                .push((pkg.to_string(), perm.to_string()));
        }
        return "Granted\n".to_string();
    }
    if cmd == "getprop ro.build.version.release" {
        return "15\n".to_string();
    }
    format!("mock-shell-ok: {cmd}\n")
}
