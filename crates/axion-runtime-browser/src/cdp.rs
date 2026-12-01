//! Chrome DevTools Protocol (CDP) command builders & live Console/Network diagnostics (`T020`, `T021`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};

/// Network request failure (`status >= 400` or transport failure) streamed to Workbench (`api.yaml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkFailureItem {
    pub url: String,
    pub method: String,
    pub status: u16,
    pub error_text: Option<String>,
    pub timestamp_ms: i64,
}

/// Console error or uncaught exception captured via CDP `Runtime.consoleAPICalled` / `exceptionThrown`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleDiagnosticItem {
    pub level: String,
    pub message: String,
    pub timestamp_ms: i64,
}

/// Live diagnostics snapshot returned by `browser.get_diagnostics`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserDiagnosticsSnapshot {
    pub console_errors: Vec<String>,
    pub network_failures: Vec<NetworkFailureItem>,
}

/// Stateful CDP command sequencer and live diagnostic ring buffer.
#[derive(Debug, Default)]
pub struct CdpSessionBridge {
    next_id: AtomicU64,
    console_events: Vec<ConsoleDiagnosticItem>,
    network_failures: Vec<NetworkFailureItem>,
}

impl CdpSessionBridge {
    /// Formats a standard CDP JSON-RPC command frame.
    pub fn build_command(&self, method: &str, params: Value) -> Value {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        json!({
            "id": id,
            "method": method,
            "params": params
        })
    }

    /// Builds `Page.navigate` CDP command.
    pub fn cmd_navigate(&self, url: &str) -> Value {
        self.build_command("Page.navigate", json!({ "url": url }))
    }

    /// Builds `Runtime.evaluate` CDP command.
    pub fn cmd_eval(&self, expression: &str, await_promise: bool) -> Value {
        self.build_command(
            "Runtime.evaluate",
            json!({
                "expression": expression,
                "returnByValue": true,
                "awaitPromise": await_promise
            }),
        )
    }

    /// Builds `Page.captureScreenshot` clipped to a picked DOM element bounding box.
    pub fn cmd_capture_clip(&self, x: f64, y: f64, width: f64, height: f64, scale: f64) -> Value {
        self.build_command(
            "Page.captureScreenshot",
            json!({
                "format": "png",
                "clip": {
                    "x": x,
                    "y": y,
                    "width": width.max(1.0),
                    "height": height.max(1.0),
                    "scale": scale.max(1.0)
                }
            }),
        )
    }

    /// Ingests an incoming CDP event message (`Runtime.consoleAPICalled`, `Runtime.exceptionThrown`,
    /// `Network.responseReceived`, `Network.loadingFailed`) into the live diagnostics stream.
    pub fn ingest_cdp_event(&mut self, event: &Value, now_ms: i64) {
        let method = event.get("method").and_then(Value::as_str).unwrap_or("");
        let params = event.get("params").unwrap_or(&Value::Null);

        match method {
            "Runtime.consoleAPICalled" => {
                let level = params.get("type").and_then(Value::as_str).unwrap_or("log");
                if matches!(level, "error" | "assert") {
                    let msg = params
                        .get("args")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|a| {
                                    a.get("value")
                                        .and_then(Value::as_str)
                                        .or_else(|| a.get("description").and_then(Value::as_str))
                                })
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                    self.console_events.push(ConsoleDiagnosticItem {
                        level: level.to_string(),
                        message: msg,
                        timestamp_ms: now_ms,
                    });
                }
            }
            "Runtime.exceptionThrown" => {
                let text = params
                    .get("exceptionDetails")
                    .and_then(|d| {
                        d.get("exception")
                            .and_then(|e| e.get("description"))
                            .or_else(|| d.get("text"))
                    })
                    .and_then(Value::as_str)
                    .unwrap_or("Uncaught exception")
                    .to_string();
                self.console_events.push(ConsoleDiagnosticItem {
                    level: "exception".to_string(),
                    message: text,
                    timestamp_ms: now_ms,
                });
            }
            "Network.responseReceived" => {
                if let Some(resp) = params.get("response") {
                    let status =
                        u16::try_from(resp.get("status").and_then(Value::as_u64).unwrap_or(200))
                            .unwrap_or(500);
                    if status >= 400 {
                        let url = resp
                            .get("url")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string();
                        let method_str = params
                            .get("method")
                            .and_then(Value::as_str)
                            .unwrap_or("GET")
                            .to_string();
                        let status_text = resp
                            .get("statusText")
                            .and_then(Value::as_str)
                            .map(ToString::to_string);
                        self.network_failures.push(NetworkFailureItem {
                            url,
                            method: method_str,
                            status,
                            error_text: status_text,
                            timestamp_ms: now_ms,
                        });
                    }
                }
            }
            "Network.loadingFailed" => {
                let err_text = params
                    .get("errorText")
                    .and_then(Value::as_str)
                    .unwrap_or("net::ERR_FAILED")
                    .to_string();
                self.network_failures.push(NetworkFailureItem {
                    url: params
                        .get("url")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    method: "GET".to_string(),
                    status: 0,
                    error_text: Some(err_text),
                    timestamp_ms: now_ms,
                });
            }
            _ => {}
        }
    }

    /// Returns all console errors and HTTP >= 400 network failures recorded at or after `since_ms`.
    #[must_use]
    pub fn diagnostics_since(&self, since_ms: i64) -> BrowserDiagnosticsSnapshot {
        BrowserDiagnosticsSnapshot {
            console_errors: self
                .console_events
                .iter()
                .filter(|c| c.timestamp_ms >= since_ms)
                .map(|c| format!("[{}] {}", c.level, c.message))
                .collect(),
            network_failures: self
                .network_failures
                .iter()
                .filter(|n| n.timestamp_ms >= since_ms)
                .cloned()
                .collect(),
        }
    }
}
