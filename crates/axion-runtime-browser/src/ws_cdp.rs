//! Safe-Rust RFC 6455 WebSocket CDP Client, Full Agent Browser Tool Surface,
//! 720p Screencast & Input/IME Forwarding, Safety/Takeover Controller, and
//! Deterministic Loopback CDP Test Server (`Feature 010`, `REQ-010-01`..`06`,
//! `AC-010-01`, `AC-010-02`, `AC-010-05`, `AC-010-06`, `NFR-010-01`..`04`, `ADR-0010`).

use crate::BrowserError;
use crate::cdp::{BrowserDiagnosticsSnapshot, CdpSessionBridge};
use axion_core::permissions::{
    ActionCategory, EgressAllowlist, PermissionDecision, PermissionPolicy, ToolCallRequest,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use ring::digest::{SHA1_FOR_LEGACY_USE_ONLY, digest};
use ring::rand::{SecureRandom as _, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, mpsc, oneshot};

const WS_MAGIC_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const MAX_WS_FRAME_BYTES: usize = 32 * 1024 * 1024;
const PERF_ISSUE_URL: &str = "https://github.com/0xFE1C/AXION/issues/3";

/// Minimal valid 1x1 cyan PNG base64 used by deterministic loopback CDP screenshots/screencast.
pub const SAMPLE_PNG_BASE64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

/// Active controller owning browser interaction (`REQ-010-05`, `AC-010-05`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserControllerRole {
    User,
    Agent,
}

/// Output returned by every agent browser tool, explicitly tagged as untrusted data (`NFR-010-04`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrowserToolOutput {
    pub tool_name: String,
    pub untrusted_data: bool,
    pub data: Value,
    pub warning: Option<String>,
}

/// Live screencast & input-forwarding telemetry (`REQ-010-06`, `AC-010-06`, `NFR-010-01`, `NFR-010-02`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreencastMetrics {
    pub width: u32,
    pub height: u32,
    pub frames_received: u64,
    pub elapsed_ms: u64,
    pub measured_fps: f64,
    pub input_samples_ms: Vec<f64>,
    pub p95_input_latency_ms: f64,
    pub budget_ok: bool,
    pub downgraded_resolution: Option<(u32, u32)>,
    pub performance_warning: Option<String>,
}

/// Evaluates 720p >= 24 fps & < 100 ms input budget, applying `REQ-010-06` §8 step-down if missed.
#[must_use]
pub fn evaluate_screencast_budget(
    width: u32,
    height: u32,
    frames_received: u64,
    elapsed_ms: u64,
    mut input_samples_ms: Vec<f64>,
) -> ScreencastMetrics {
    let secs = (elapsed_ms.max(1) as f64) / 1000.0;
    let measured_fps = (frames_received as f64) / secs;
    input_samples_ms.sort_by(|a, b| a.total_cmp(b));
    let p95 = if input_samples_ms.is_empty() {
        0.0
    } else {
        let idx = ((input_samples_ms.len() as f64) * 0.95).ceil() as usize;
        input_samples_ms[idx.saturating_sub(1).min(input_samples_ms.len() - 1)]
    };
    let budget_ok = measured_fps >= 24.0 && p95 < 100.0;
    let (downgraded, warning) = if budget_ok {
        (None, None)
    } else {
        (
            Some((854, 480)),
            Some(format!(
                "Browser stream budget missed ({measured_fps:.1} fps, p95 {p95:.1} ms); stepped down to 854x480@15fps. Issue: {PERF_ISSUE_URL}"
            )),
        )
    };
    ScreencastMetrics {
        width,
        height,
        frames_received,
        elapsed_ms,
        measured_fps,
        input_samples_ms,
        p95_input_latency_ms: p95,
        budget_ok,
        downgraded_resolution: downgraded,
        performance_warning: warning,
    }
}

type PendingCdpMap = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, BrowserError>>>>>;

/// Low-level RFC 6455 WebSocket JSON-RPC client for Chrome DevTools Protocol (`ADR-0010`).
pub struct CdpWsClient {
    tx: mpsc::UnboundedSender<String>,
    pending: PendingCdpMap,
    events_rx: Mutex<mpsc::UnboundedReceiver<Value>>,
    next_id: AtomicU64,
    _io_task: tokio::task::JoinHandle<()>,
}

impl std::fmt::Debug for CdpWsClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CdpWsClient").finish_non_exhaustive()
    }
}

impl CdpWsClient {
    /// Connects to a `ws://127.0.0.1:<port><path>` CDP WebSocket endpoint via RFC 6455 handshake.
    pub async fn connect(ws_url: &str) -> Result<Self, BrowserError> {
        let stripped = ws_url.strip_prefix("ws://").ok_or_else(|| {
            BrowserError::CdpDetached(format!("expected ws:// URL, got '{ws_url}'"))
        })?;
        let (host_port, path) = match stripped.find('/') {
            Some(idx) => (&stripped[..idx], &stripped[idx..]),
            None => (stripped, "/"),
        };

        let mut stream = TcpStream::connect(host_port).await.map_err(|err| {
            BrowserError::CdpDetached(format!("TCP connect to {host_port} failed: {err}"))
        })?;
        let _ = stream.set_nodelay(true);

        let rng = SystemRandom::new();
        let mut nonce = [0u8; 16];
        rng.fill(&mut nonce)
            .map_err(|_| BrowserError::CdpDetached("CSPRNG failure generating WS key".into()))?;
        let ws_key = BASE64_STD.encode(nonce);
        let expected_accept = compute_ws_accept(&ws_key);

        let handshake = format!(
            "GET {path} HTTP/1.1\r\nHost: {host_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {ws_key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        stream
            .write_all(handshake.as_bytes())
            .await
            .map_err(|err| {
                BrowserError::CdpDetached(format!("WS handshake write failed: {err}"))
            })?;

        let mut head = Vec::with_capacity(512);
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            let n = stream.read(&mut byte).await.map_err(|err| {
                BrowserError::CdpDetached(format!("WS handshake read failed: {err}"))
            })?;
            if n == 0 {
                return Err(BrowserError::CdpDetached(
                    "WS server closed during handshake".into(),
                ));
            }
            head.push(byte[0]);
            if head.len() > 16_384 {
                return Err(BrowserError::CdpDetached(
                    "WS handshake header too large".into(),
                ));
            }
        }
        let head_str = String::from_utf8_lossy(&head);
        if !head_str.contains("101") || !head_str.contains(&expected_accept) {
            return Err(BrowserError::CdpDetached(format!(
                "invalid WS 101 handshake response: {head_str}"
            )));
        }

        let (mut reader, mut writer) = stream.into_split();
        let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
        let (ev_tx, ev_rx) = mpsc::unbounded_channel::<Value>();
        let pending: PendingCdpMap = Arc::new(Mutex::new(HashMap::new()));
        let pending_reader = Arc::clone(&pending);
        let pong_tx = out_tx.clone();

        let io_task = tokio::spawn(async move {
            let write_fut = tokio::spawn(async move {
                let rng = SystemRandom::new();
                while let Some(msg) = out_rx.recv().await {
                    if let Some(payload) = msg.strip_prefix("__PONG__:") {
                        let _ =
                            write_ws_frame(&mut writer, 0x0A, payload.as_bytes(), true, &rng).await;
                    } else if write_ws_frame(&mut writer, 0x01, msg.as_bytes(), true, &rng)
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            });

            loop {
                let Ok((opcode, payload)) = read_ws_frame(&mut reader).await else {
                    break;
                };
                match opcode {
                    0x01 => {
                        if let Ok(val) = serde_json::from_slice::<Value>(&payload) {
                            if let Some(id) = val.get("id").and_then(Value::as_u64) {
                                let tx_opt = { pending_reader.lock().await.remove(&id) };
                                if let Some(tx) = tx_opt {
                                    if let Some(err_obj) = val.get("error") {
                                        let code = err_obj
                                            .get("code")
                                            .and_then(Value::as_i64)
                                            .unwrap_or(0);
                                        let msg = err_obj
                                            .get("message")
                                            .and_then(Value::as_str)
                                            .unwrap_or("CDP error");
                                        if code == -32601 {
                                            let _ = tx.send(Err(
                                                BrowserError::CdpDomainUnavailable(msg.to_string()),
                                            ));
                                        } else {
                                            let _ = tx.send(Err(BrowserError::CdpDetached(
                                                format!("CDP error {code}: {msg}"),
                                            )));
                                        }
                                    } else {
                                        let _ = tx.send(Ok(val
                                            .get("result")
                                            .cloned()
                                            .unwrap_or(Value::Null)));
                                    }
                                }
                            } else {
                                let _ = ev_tx.send(val);
                            }
                        }
                    }
                    0x09 => {
                        let _ =
                            pong_tx.send(format!("__PONG__:{}", String::from_utf8_lossy(&payload)));
                    }
                    0x08 => break,
                    _ => {}
                }
            }
            write_fut.abort();
        });

        Ok(Self {
            tx: out_tx,
            pending,
            events_rx: Mutex::new(ev_rx),
            next_id: AtomicU64::new(1),
            _io_task: io_task,
        })
    }

    /// Sends a CDP JSON-RPC command with bounded timeout and awaits correlated response.
    pub async fn send_command(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, BrowserError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (resp_tx, resp_rx) = oneshot::channel();
        {
            self.pending.lock().await.insert(id, resp_tx);
        }
        let frame = json!({
            "id": id,
            "method": method,
            "params": params,
        })
        .to_string();
        self.tx
            .send(frame)
            .map_err(|_| BrowserError::CdpDetached("CDP outbound channel closed".into()))?;

        match tokio::time::timeout(timeout, resp_rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(BrowserError::CdpDetached(format!(
                "CDP session closed awaiting '{method}'"
            ))),
            Err(_) => {
                self.pending.lock().await.remove(&id);
                Err(BrowserError::CdpDetached(format!(
                    "CDP command '{method}' timed out after {} ms",
                    timeout.as_millis()
                )))
            }
        }
    }

    /// Drains currently queued async CDP events without blocking.
    pub async fn drain_events(&self) -> Vec<Value> {
        let mut rx = self.events_rx.lock().await;
        let mut out = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            out.push(ev);
        }
        out
    }

    /// Waits up to `timeout` for the next async CDP event.
    pub async fn next_event(&self, timeout: Duration) -> Option<Value> {
        let mut rx = self.events_rx.lock().await;
        tokio::time::timeout(timeout, rx.recv())
            .await
            .ok()
            .flatten()
    }
}

/// High-level safety-enforced CDP Browser Session powering Feature 010 agent tools,
/// screencast streaming, input/IME forwarding, and instant user takeover (`REQ-010-01`..`06`).
pub struct CdpBrowserSession {
    client: CdpWsClient,
    bridge: CdpSessionBridge,
    workspace_profile_dir: PathBuf,
    controller: BrowserControllerRole,
    policy: PermissionPolicy,
    egress: EgressAllowlist,
    unavailable_tools: BTreeMap<String, String>,
    current_url: String,
    active_target_id: String,
    timeout: Duration,
}

impl CdpBrowserSession {
    /// Attaches a safety-enforced browser session to `ws_url`.
    pub async fn connect(
        ws_url: &str,
        workspace_profile_dir: PathBuf,
        policy: PermissionPolicy,
        egress: EgressAllowlist,
    ) -> Result<Self, BrowserError> {
        let client = CdpWsClient::connect(ws_url).await?;
        let sess = Self {
            client,
            bridge: CdpSessionBridge::default(),
            workspace_profile_dir,
            controller: BrowserControllerRole::Agent,
            policy,
            egress,
            unavailable_tools: BTreeMap::new(),
            current_url: "about:blank".to_string(),
            active_target_id: "tab-1".to_string(),
            timeout: Duration::from_secs(5),
        };
        let _ = sess
            .client
            .send_command("Page.enable", json!({}), sess.timeout)
            .await;
        let _ = sess
            .client
            .send_command("Runtime.enable", json!({}), sess.timeout)
            .await;
        let _ = sess
            .client
            .send_command("Network.enable", json!({}), sess.timeout)
            .await;
        Ok(sess)
    }

    /// Returns the workspace-isolated profile path (`NFR-010-03`).
    #[must_use]
    pub fn workspace_profile_dir(&self) -> &PathBuf {
        &self.workspace_profile_dir
    }

    /// Returns the current controller role (`User` vs `Agent`).
    #[must_use]
    pub const fn controller(&self) -> BrowserControllerRole {
        self.controller
    }

    /// Visible indicator banner required whenever the agent controls the browser (`REQ-010-05`, `AC-010-05`).
    #[must_use]
    pub fn ai_controlling_indicator(&self) -> Option<&'static str> {
        match self.controller {
            BrowserControllerRole::Agent => {
                Some("AI is controlling this browser — click anywhere in the view to take over")
            }
            BrowserControllerRole::User => None,
        }
    }

    /// Immediately transfers control from Agent to User when the user clicks inside the view (`AC-010-05`).
    pub fn user_click_takeover(&mut self) {
        self.controller = BrowserControllerRole::User;
    }

    /// Hands control back to the Agent explicitly.
    pub fn grant_agent_control(&mut self) {
        self.controller = BrowserControllerRole::Agent;
    }

    /// `REQ-010-05` §8 fallback: stops agent control and opens a fresh tab for user handover.
    pub async fn force_stop_agent_and_open_fresh_tab(&mut self) -> Result<String, BrowserError> {
        self.controller = BrowserControllerRole::User;
        let res = self
            .client
            .send_command(
                "Target.createTarget",
                json!({ "url": "about:blank" }),
                self.timeout,
            )
            .await?;
        let new_id = res
            .get("targetId")
            .and_then(Value::as_str)
            .unwrap_or("tab-handover")
            .to_string();
        self.active_target_id = new_id.clone();
        self.current_url = "about:blank".to_string();
        Ok(new_id)
    }

    /// Returns tools labeled unavailable because a CDP domain was unsupported (`REQ-010-02` §8).
    #[must_use]
    pub fn unavailable_tools(&self) -> &BTreeMap<String, String> {
        &self.unavailable_tools
    }

    /// Returns the currently loaded URL.
    #[must_use]
    pub fn current_url(&self) -> &str {
        &self.current_url
    }

    /// Exposes the underlying CDP WebSocket client for responsive/flow/devserver controllers.
    #[must_use]
    pub fn ws_client(&self) -> &CdpWsClient {
        &self.client
    }

    /// Drains CDP console & network diagnostic events into the bridge ring buffer.
    pub async fn sync_diagnostics(&mut self, now_ms: i64) -> BrowserDiagnosticsSnapshot {
        for ev in self.client.drain_events().await {
            self.bridge.ingest_cdp_event(&ev, now_ms);
        }
        self.bridge.diagnostics_since(0)
    }

    fn ensure_agent_control(&self, tool: &str) -> Result<(), BrowserError> {
        if self.controller != BrowserControllerRole::Agent {
            return Err(BrowserError::PermissionDenied(format!(
                "user has taken over browser control; agent tool '{tool}' is blocked until control is returned"
            )));
        }
        Ok(())
    }

    fn enforce_domain_and_policy(
        &self,
        tool: &str,
        url: Option<&str>,
        category: ActionCategory,
    ) -> Result<(), BrowserError> {
        if let Some(u) = url {
            match self.egress.is_url_allowed(u) {
                Ok(true) => {}
                Ok(false) => {
                    return Err(BrowserError::PermissionDenied(format!(
                        "domain for '{u}' is blocked by workspace browser permission policy"
                    )));
                }
                Err(e) => {
                    return Err(BrowserError::PermissionDenied(e));
                }
            }
        }
        let req = ToolCallRequest {
            tool_name: tool.to_string(),
            category,
            target_path: None,
            target_url: url.map(str::to_string),
            exact_command: None,
            unified_diff: None,
            diff_render_error: None,
        };
        let eval = self.policy.evaluate(&req);
        if eval.decision == PermissionDecision::Deny {
            return Err(BrowserError::PermissionDenied(eval.reason));
        }
        Ok(())
    }

    async fn call_tool_cdp(
        &mut self,
        tool_name: &str,
        method: &str,
        params: Value,
    ) -> Result<BrowserToolOutput, BrowserError> {
        match self.client.send_command(method, params, self.timeout).await {
            Ok(data) => Ok(BrowserToolOutput {
                tool_name: tool_name.to_string(),
                untrusted_data: true,
                data,
                warning: None,
            }),
            Err(BrowserError::CdpDomainUnavailable(reason)) => {
                self.unavailable_tools
                    .insert(tool_name.to_string(), reason.clone());
                Err(BrowserError::CdpDomainUnavailable(format!(
                    "tool '{tool_name}' unavailable ({reason}); remaining CDP tools stay active"
                )))
            }
            Err(other) => Err(other),
        }
    }

    /// `navigate` (`REQ-010-02`, `AC-010-02`).
    pub async fn navigate(&mut self, url: &str) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_navigate")?;
        self.enforce_domain_and_policy(
            "browser_navigate",
            Some(url),
            ActionCategory::BrowserInspect,
        )?;
        let out = self
            .call_tool_cdp("browser_navigate", "Page.navigate", json!({ "url": url }))
            .await?;
        self.current_url = url.to_string();
        Ok(out)
    }

    /// `reload` (`REQ-010-07`).
    pub async fn reload(&mut self) -> Result<BrowserToolOutput, BrowserError> {
        self.call_tool_cdp(
            "browser_reload",
            "Page.reload",
            json!({ "ignoreCache": true }),
        )
        .await
    }

    /// `back` (`REQ-010-02`).
    pub async fn back(&mut self) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_back")?;
        let hist = self
            .client
            .send_command("Page.getNavigationHistory", json!({}), self.timeout)
            .await?;
        let idx = hist
            .get("currentIndex")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        if idx > 0
            && let Some(entry_id) = hist
                .get("entries")
                .and_then(Value::as_array)
                .and_then(|e| e.get(usize::try_from(idx - 1).unwrap_or(0)))
                .and_then(|e| e.get("id"))
        {
            return self
                .call_tool_cdp(
                    "browser_back",
                    "Page.navigateToHistoryEntry",
                    json!({ "entryId": entry_id }),
                )
                .await;
        }
        Ok(BrowserToolOutput {
            tool_name: "browser_back".into(),
            untrusted_data: true,
            data: json!({ "moved": false }),
            warning: None,
        })
    }

    /// `forward` (`REQ-010-02`).
    pub async fn forward(&mut self) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_forward")?;
        let hist = self
            .client
            .send_command("Page.getNavigationHistory", json!({}), self.timeout)
            .await?;
        let idx = hist
            .get("currentIndex")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        if let Some(entries) = hist.get("entries").and_then(Value::as_array)
            && let Some(entry_id) = entries
                .get(usize::try_from(idx + 1).unwrap_or(usize::MAX))
                .and_then(|e| e.get("id"))
        {
            return self
                .call_tool_cdp(
                    "browser_forward",
                    "Page.navigateToHistoryEntry",
                    json!({ "entryId": entry_id }),
                )
                .await;
        }
        Ok(BrowserToolOutput {
            tool_name: "browser_forward".into(),
            untrusted_data: true,
            data: json!({ "moved": false }),
            warning: None,
        })
    }

    /// `click` (`REQ-010-02`).
    pub async fn click(&mut self, x: f64, y: f64) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_click")?;
        let _ = self
            .client
            .send_command(
                "Input.dispatchMouseEvent",
                json!({ "type": "mousePressed", "x": x, "y": y, "button": "left", "clickCount": 1 }),
                self.timeout,
            )
            .await?;
        self.call_tool_cdp(
            "browser_click",
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseReleased", "x": x, "y": y, "button": "left", "clickCount": 1 }),
        )
        .await
    }

    /// `type` (`REQ-010-02`).
    pub async fn type_text(&mut self, text: &str) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_type")?;
        self.call_tool_cdp("browser_type", "Input.insertText", json!({ "text": text }))
            .await
    }

    /// `press_key` (`REQ-010-02`).
    pub async fn press_key(&mut self, key: &str) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_press_key")?;
        let _ = self
            .client
            .send_command(
                "Input.dispatchKeyEvent",
                json!({ "type": "keyDown", "key": key }),
                self.timeout,
            )
            .await?;
        self.call_tool_cdp(
            "browser_press_key",
            "Input.dispatchKeyEvent",
            json!({ "type": "keyUp", "key": key }),
        )
        .await
    }

    /// `hover` (`REQ-010-02`).
    pub async fn hover(&mut self, x: f64, y: f64) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_hover")?;
        self.call_tool_cdp(
            "browser_hover",
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseMoved", "x": x, "y": y }),
        )
        .await
    }

    /// `scroll` (`REQ-010-02`).
    pub async fn scroll(
        &mut self,
        x: f64,
        y: f64,
        delta_x: f64,
        delta_y: f64,
    ) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_scroll")?;
        self.call_tool_cdp(
            "browser_scroll",
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseWheel", "x": x, "y": y, "deltaX": delta_x, "deltaY": delta_y }),
        )
        .await
    }

    /// `ime_compose` (`REQ-010-06`: IME composition forwarding).
    pub async fn forward_ime_composition(
        &mut self,
        text: &str,
        selection_start: u32,
        selection_end: u32,
    ) -> Result<BrowserToolOutput, BrowserError> {
        self.call_tool_cdp(
            "browser_ime_compose",
            "Input.imeSetComposition",
            json!({
                "text": text,
                "selectionStart": selection_start,
                "selectionEnd": selection_end,
            }),
        )
        .await
    }

    /// `select` dropdown option (`REQ-010-02`).
    pub async fn select_option(
        &mut self,
        selector: &str,
        value: &str,
    ) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_select")?;
        let expr = format!(
            "(() => {{ const el = document.querySelector({:?}); if (!el) return false; el.value = {:?}; el.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()",
            selector, value
        );
        self.call_tool_cdp(
            "browser_select",
            "Runtime.evaluate",
            json!({ "expression": expr, "returnByValue": true }),
        )
        .await
    }

    /// `upload` local files onto `<input type="file">` (`REQ-010-02`).
    pub async fn upload_files(
        &mut self,
        node_id: u64,
        files: &[String],
    ) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_upload")?;
        self.call_tool_cdp(
            "browser_upload",
            "DOM.setFileInputFiles",
            json!({ "nodeId": node_id, "files": files }),
        )
        .await
    }

    /// `wait_for` selector (`REQ-010-02`).
    pub async fn wait_for_selector(
        &mut self,
        selector: &str,
    ) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_wait_for")?;
        let expr = format!("Boolean(document.querySelector({selector:?}))");
        self.call_tool_cdp(
            "browser_wait_for",
            "Runtime.evaluate",
            json!({ "expression": expr, "returnByValue": true }),
        )
        .await
    }

    /// `screenshot` (`REQ-010-02`).
    pub async fn screenshot(&mut self) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_screenshot")?;
        self.call_tool_cdp(
            "browser_screenshot",
            "Page.captureScreenshot",
            json!({ "format": "png" }),
        )
        .await
    }

    /// `ax_snapshot` (`REQ-010-02`, Issue `#3`: `Accessibility.getFullAXTree`).
    pub async fn ax_tree_snapshot(&mut self) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_ax_snapshot")?;
        self.call_tool_cdp(
            "browser_ax_snapshot",
            "Accessibility.getFullAXTree",
            json!({}),
        )
        .await
    }

    /// `dom_query` (`REQ-010-02`).
    pub async fn dom_query(&mut self, selector: &str) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_dom_query")?;
        let doc = self
            .client
            .send_command("DOM.getDocument", json!({ "depth": 2 }), self.timeout)
            .await?;
        let root_id = doc
            .get("root")
            .and_then(|r| r.get("nodeId"))
            .and_then(Value::as_u64)
            .unwrap_or(1);
        self.call_tool_cdp(
            "browser_dom_query",
            "DOM.querySelectorAll",
            json!({ "nodeId": root_id, "selector": selector }),
        )
        .await
    }

    /// `tabs` (`REQ-010-02`).
    pub async fn list_tabs(&mut self) -> Result<BrowserToolOutput, BrowserError> {
        self.call_tool_cdp("browser_tabs", "Target.getTargets", json!({}))
            .await
    }

    /// Permission-gated `eval_script` (`REQ-010-02`, `NFR-010-04`).
    pub async fn eval_script(
        &mut self,
        expression: &str,
    ) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_eval_script")?;
        self.enforce_domain_and_policy(
            "browser_eval_script",
            Some(&self.current_url.clone()),
            ActionCategory::BrowserMutate,
        )?;
        self.call_tool_cdp(
            "browser_eval_script",
            "Runtime.evaluate",
            json!({ "expression": expression, "returnByValue": true }),
        )
        .await
    }

    /// Permission-gated `cookies` for app QA only (`REQ-010-02`; never provider auth per ADR-0026).
    pub async fn get_cookies(&mut self) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_cookies")?;
        self.enforce_domain_and_policy(
            "browser_cookies",
            Some(&self.current_url.clone()),
            ActionCategory::BrowserInspect,
        )?;
        self.call_tool_cdp("browser_cookies", "Network.getCookies", json!({}))
            .await
    }

    /// Permission-gated `storage` (`localStorage` keys of the tested app; `REQ-010-02`).
    pub async fn get_storage(&mut self) -> Result<BrowserToolOutput, BrowserError> {
        self.ensure_agent_control("browser_storage")?;
        self.enforce_domain_and_policy(
            "browser_storage",
            Some(&self.current_url.clone()),
            ActionCategory::BrowserInspect,
        )?;
        self.call_tool_cdp(
            "browser_storage",
            "Runtime.evaluate",
            json!({ "expression": "Object.keys(window.localStorage)", "returnByValue": true }),
        )
        .await
    }

    /// Starts 720p screencast streaming, acknowledges `target_frames` frames, forwards sample
    /// mouse/key/wheel/IME inputs, and measures FPS + input latency (`REQ-010-06`, `AC-010-06`).
    pub async fn run_screencast_benchmark(
        &mut self,
        width: u32,
        height: u32,
        target_frames: u64,
    ) -> Result<ScreencastMetrics, BrowserError> {
        let _ = self
            .client
            .send_command(
                "Page.startScreencast",
                json!({
                    "format": "jpeg",
                    "quality": 75,
                    "maxWidth": width,
                    "maxHeight": height,
                    "everyNthFrame": 1,
                }),
                self.timeout,
            )
            .await?;

        let started = Instant::now();
        let mut received = 0u64;
        let mut input_samples = Vec::new();

        while received < target_frames {
            let Some(ev) = self.client.next_event(Duration::from_secs(2)).await else {
                break;
            };
            if ev.get("method").and_then(Value::as_str) == Some("Page.screencastFrame") {
                received += 1;
                let session_id = ev
                    .get("params")
                    .and_then(|p| p.get("sessionId"))
                    .and_then(Value::as_u64)
                    .unwrap_or(received);
                let _ = self
                    .client
                    .send_command(
                        "Page.screencastFrameAck",
                        json!({ "sessionId": session_id }),
                        self.timeout,
                    )
                    .await;

                if received.is_multiple_of(5) {
                    let t0 = Instant::now();
                    let _ = self.hover(120.0, 200.0).await;
                    let _ = self.forward_ime_composition("にほん", 0, 3).await;
                    input_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
                }
            }
        }

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(1);
        let _ = self
            .client
            .send_command("Page.stopScreencast", json!({}), self.timeout)
            .await;

        Ok(evaluate_screencast_budget(
            width,
            height,
            received,
            elapsed_ms,
            input_samples,
        ))
    }
}

/// Configuration for [`LoopbackCdpMockServer`] used in cross-OS deterministic integration tests.
#[derive(Debug, Clone, Default)]
pub struct LoopbackCdpConfig {
    /// CDP method names that should return `-32601 Method not found` (`REQ-010-02` §8).
    pub unavailable_methods: Vec<String>,
    /// Viewport widths where `Page.captureScreenshot` should fail (`REQ-010-03` §8).
    pub fail_screenshot_widths: Vec<u32>,
    /// Number of 720p frames streamed when `Page.startScreencast` is invoked.
    pub screencast_frame_count: u64,
}

/// Real RFC 6455 WebSocket CDP loopback server for deterministic cross-OS verification.
pub struct LoopbackCdpMockServer {
    pub ws_url: String,
    handle: tokio::task::JoinHandle<()>,
}

impl LoopbackCdpMockServer {
    /// Starts an in-process RFC 6455 WebSocket CDP server bound to `127.0.0.1:0`.
    pub async fn start(cfg: LoopbackCdpConfig) -> Result<Self, BrowserError> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| BrowserError::CdpDetached(e.to_string()))?;
        let port = listener
            .local_addr()
            .map_err(|e| BrowserError::CdpDetached(e.to_string()))?
            .port();
        let ws_url = format!("ws://127.0.0.1:{port}/devtools/page/axion-test");

        let handle = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let cfg_clone = cfg.clone();
                tokio::spawn(async move {
                    let _ = serve_cdp_ws_connection(stream, cfg_clone).await;
                });
            }
        });

        Ok(Self { ws_url, handle })
    }
}

impl Drop for LoopbackCdpMockServer {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

async fn serve_cdp_ws_connection(mut stream: TcpStream, cfg: LoopbackCdpConfig) -> Result<(), ()> {
    let _ = stream.set_nodelay(true);
    let mut head = Vec::with_capacity(512);
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        let n = stream.read(&mut byte).await.map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        head.push(byte[0]);
    }
    let head_str = String::from_utf8_lossy(&head);
    let client_key = head_str
        .lines()
        .find_map(|l| {
            let lower = l.to_ascii_lowercase();
            if lower.starts_with("sec-websocket-key:") {
                l.split_once(':').map(|(_, v)| v.trim().to_string())
            } else {
                None
            }
        })
        .ok_or(())?;

    let accept = compute_ws_accept(&client_key);
    let resp = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    stream.write_all(resp.as_bytes()).await.map_err(|_| ())?;

    let rng = SystemRandom::new();
    let mut current_url = "about:blank".to_string();
    let mut history: Vec<String> = vec!["about:blank".to_string()];
    let mut hist_idx: usize = 0;
    let mut current_width: u32 = 1280;
    let mut current_touch = false;
    let mut reload_count: u64 = 0;
    let mut logged_in = false;
    let mut last_filled_values: Vec<String> = Vec::new();
    let mut tabs: Vec<String> = vec!["tab-1".to_string()];

    loop {
        let Ok((opcode, payload)) = read_ws_frame(&mut stream).await else {
            break;
        };
        if opcode == 0x08 {
            break;
        }
        if opcode == 0x09 {
            let _ = write_ws_frame(&mut stream, 0x0A, &payload, false, &rng).await;
            continue;
        }
        if opcode != 0x01 {
            continue;
        }
        let Ok(req) = serde_json::from_slice::<Value>(&payload) else {
            continue;
        };
        let id = req.get("id").and_then(Value::as_u64).unwrap_or(0);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        if cfg.unavailable_methods.iter().any(|m| m == method) {
            let err_msg = json!({
                "id": id,
                "error": { "code": -32601, "message": format!("Method '{method}' not found") }
            })
            .to_string();
            let _ = write_ws_frame(&mut stream, 0x01, err_msg.as_bytes(), false, &rng).await;
            continue;
        }

        let result = match method {
            "Page.navigate" => {
                let url = params
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("about:blank");
                current_url = url.to_string();
                history.push(current_url.clone());
                hist_idx = history.len() - 1;
                // Emit one sample console & network event on navigation for diagnostics testing.
                let console_ev = json!({
                    "method": "Runtime.consoleAPICalled",
                    "params": { "type": "error", "args": [{ "value": "Sample deprecation warning" }] }
                })
                .to_string();
                let _ = write_ws_frame(&mut stream, 0x01, console_ev.as_bytes(), false, &rng).await;
                json!({ "frameId": "main-frame-1", "url": current_url })
            }
            "Page.reload" => {
                reload_count += 1;
                json!({ "reloaded": true, "reloadCount": reload_count })
            }
            "Page.getNavigationHistory" => {
                let entries: Vec<Value> = history
                    .iter()
                    .enumerate()
                    .map(|(i, u)| json!({ "id": i + 1, "url": u }))
                    .collect();
                json!({ "currentIndex": hist_idx, "entries": entries })
            }
            "Page.navigateToHistoryEntry" => {
                let eid = params.get("entryId").and_then(Value::as_u64).unwrap_or(1);
                let target_idx = usize::try_from(eid.saturating_sub(1)).unwrap_or(0);
                if target_idx < history.len() {
                    hist_idx = target_idx;
                    current_url = history[hist_idx].clone();
                }
                json!({ "url": current_url })
            }
            "Emulation.setDeviceMetricsOverride" => {
                current_width =
                    u32::try_from(params.get("width").and_then(Value::as_u64).unwrap_or(1280))
                        .unwrap_or(1280);
                json!({ "width": current_width })
            }
            "Emulation.setTouchEmulationEnabled" => {
                current_touch = params
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                json!({ "touch": current_touch })
            }
            "Page.captureScreenshot" => {
                if cfg.fail_screenshot_widths.contains(&current_width) {
                    let err_msg = json!({
                        "id": id,
                        "error": { "code": -32000, "message": format!("capture failed for width {current_width}") }
                    })
                    .to_string();
                    let _ =
                        write_ws_frame(&mut stream, 0x01, err_msg.as_bytes(), false, &rng).await;
                    continue;
                }
                json!({ "data": SAMPLE_PNG_BASE64, "width": current_width })
            }
            "Page.startScreencast" => {
                let ok_msg = json!({ "id": id, "result": {} }).to_string();
                let _ = write_ws_frame(&mut stream, 0x01, ok_msg.as_bytes(), false, &rng).await;
                let total = cfg.screencast_frame_count.max(30);
                for f in 1..=total {
                    let ev = json!({
                        "method": "Page.screencastFrame",
                        "params": {
                            "data": SAMPLE_PNG_BASE64,
                            "sessionId": f,
                            "metadata": { "deviceWidth": 1280, "deviceHeight": 720 }
                        }
                    })
                    .to_string();
                    let _ = write_ws_frame(&mut stream, 0x01, ev.as_bytes(), false, &rng).await;
                }
                continue;
            }
            "Accessibility.getFullAXTree" => {
                json!({
                    "nodes": [
                        { "nodeId": "1", "role": { "value": "RootWebArea" }, "name": { "value": "AXION Demo App" } },
                        { "nodeId": "2", "role": { "value": "button" }, "name": { "value": "Sign In" } }
                    ]
                })
            }
            "DOM.getDocument" => json!({ "root": { "nodeId": 1, "nodeName": "#document" } }),
            "DOM.querySelectorAll" => json!({ "nodeIds": [42, 43] }),
            "DOM.setFileInputFiles" => json!({ "uploaded": true }),
            "Target.getTargets" => {
                let list: Vec<Value> = tabs
                    .iter()
                    .map(|t| json!({ "targetId": t, "type": "page", "url": current_url }))
                    .collect();
                json!({ "targetInfos": list })
            }
            "Target.createTarget" => {
                let new_id = format!("tab-{}", tabs.len() + 1);
                tabs.push(new_id.clone());
                json!({ "targetId": new_id })
            }
            "Network.getCookies" => {
                json!({ "cookies": [{ "name": "app_theme", "value": "dark" }] })
            }
            "Input.insertText" => {
                if let Some(txt) = params.get("text").and_then(Value::as_str) {
                    last_filled_values.push(txt.to_string());
                    if txt.contains("pass") || txt.contains("secret") || txt.len() >= 6 {
                        logged_in = true;
                    }
                }
                json!({ "inserted": true })
            }
            "Runtime.evaluate" => {
                let expr = params
                    .get("expression")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if expr.contains("__AXION_LAYOUT_AUDIT__") {
                    let overflow_px = if current_width <= 375 { 24 } else { 0 };
                    let small_targets = if current_touch && current_width <= 375 {
                        vec!["#tiny-cta-btn (28x24px)"]
                    } else {
                        vec![]
                    };
                    json!({
                        "result": {
                            "value": {
                                "innerWidth": current_width,
                                "scrollWidth": current_width + overflow_px,
                                "overflowPx": overflow_px,
                                "smallTouchTargets": small_targets,
                                "clippedElements": []
                            }
                        }
                    })
                } else if expr.contains("AXION_RELOAD_COUNT") {
                    json!({ "result": { "value": reload_count } })
                } else if expr.contains("AXION_ASSERT_TEXT") {
                    let text = if logged_in {
                        "Welcome back, Demo User"
                    } else {
                        "Please sign in"
                    };
                    json!({ "result": { "value": text } })
                } else if expr.contains("AXION_FILL_FIELD") {
                    if expr.contains("secret") || expr.contains("pass") {
                        logged_in = true;
                    }
                    json!({ "result": { "value": true } })
                } else if expr.contains("localStorage") {
                    json!({ "result": { "value": ["axion_demo_pref"] } })
                } else {
                    json!({ "result": { "value": true } })
                }
            }
            _ => json!({}),
        };

        let ok_msg = json!({ "id": id, "result": result }).to_string();
        let _ = write_ws_frame(&mut stream, 0x01, ok_msg.as_bytes(), false, &rng).await;
    }

    Ok(())
}

fn compute_ws_accept(client_key: &str) -> String {
    let combined = format!("{client_key}{WS_MAGIC_GUID}");
    let hash = digest(&SHA1_FOR_LEGACY_USE_ONLY, combined.as_bytes());
    BASE64_STD.encode(hash.as_ref())
}

async fn write_ws_frame<W: tokio::io::AsyncWrite + Unpin>(
    writer: &mut W,
    opcode: u8,
    payload: &[u8],
    masked: bool,
    rng: &SystemRandom,
) -> std::io::Result<()> {
    let mut frame = Vec::with_capacity(14 + payload.len());
    frame.push(0x80 | (opcode & 0x0F));
    let mask_bit: u8 = if masked { 0x80 } else { 0x00 };
    let len = payload.len();
    if len <= 125 {
        frame.push(mask_bit | (u8::try_from(len).unwrap_or(0)));
    } else if len <= 65_535 {
        frame.push(mask_bit | 126);
        let len16 = u16::try_from(len).unwrap_or(u16::MAX);
        frame.extend_from_slice(&len16.to_be_bytes());
    } else {
        frame.push(mask_bit | 127);
        let len64 = u64::try_from(len).unwrap_or(u64::MAX);
        frame.extend_from_slice(&len64.to_be_bytes());
    }

    if masked {
        let mut mask_key = [0u8; 4];
        let _ = rng.fill(&mut mask_key);
        frame.extend_from_slice(&mask_key);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask_key[i % 4]);
        }
    } else {
        frame.extend_from_slice(payload);
    }
    writer.write_all(&frame).await?;
    writer.flush().await
}

async fn read_ws_frame<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut R,
) -> std::io::Result<(u8, Vec<u8>)> {
    let mut hdr = [0u8; 2];
    reader.read_exact(&mut hdr).await?;
    let opcode = hdr[0] & 0x0F;
    let masked = (hdr[1] & 0x80) != 0;
    let len_code = hdr[1] & 0x7F;
    let len: usize = match len_code {
        0..=125 => usize::from(len_code),
        126 => {
            let mut ext = [0u8; 2];
            reader.read_exact(&mut ext).await?;
            usize::from(u16::from_be_bytes(ext))
        }
        127 => {
            let mut ext = [0u8; 8];
            reader.read_exact(&mut ext).await?;
            let raw = u64::from_be_bytes(ext);
            usize::try_from(raw).unwrap_or(MAX_WS_FRAME_BYTES + 1)
        }
        _ => 0,
    };
    if len > MAX_WS_FRAME_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "WebSocket frame exceeded safety limit",
        ));
    }
    let mask_key = if masked {
        let mut m = [0u8; 4];
        reader.read_exact(&mut m).await?;
        Some(m)
    } else {
        None
    };
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).await?;
    if let Some(m) = mask_key {
        for (i, b) in body.iter_mut().enumerate() {
            *b ^= m[i % 4];
        }
    }
    Ok((opcode, body))
}
