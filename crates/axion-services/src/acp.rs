//! Agent Client Protocol (ACP v1) External Agent Host & Subprocess `stream-json` Fallback
//! (`Feature 007`, `REQ-007-04`, `AC-007-04`, `NFR-007-03`, `ADR-0008`).
//!
//! Hosts external coding agents over ACP JSON-RPC (`stdio`) under AXION host-side
//! [`PermissionPolicy`] gating and `<= 1 s` [`KillSwitchCoordinator`] cancellation.
//! When a target binary does not speak ACP, degrades cleanly to `subprocess/stream-json`
//! and labels the reduced capability (`REQ-007-04` §8).

use crate::ServiceError;
use crate::killswitch::{CancellationSignal, KillSwitchCoordinator, SubsystemKind};
use axion_core::permissions::{
    ActionCategory, PermissionDecision, PermissionPolicy, ToolCallRequest,
};
use axion_runtime_desktop::safety::terminate_process_tree;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

/// ACP protocol version negotiated during `session/initialize`.
pub const ACP_PROTOCOL_VERSION: &str = "1.0";

/// Active transport mode used to host an external agent (`REQ-007-04` §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcpTransportMode {
    /// Native ACP v1 JSON-RPC session over stdio.
    AcpV1JsonRpc,
    /// Fallback subprocess `stream-json` mode when binary lacks ACP support.
    SubprocessStreamJsonFallback,
}

/// Configuration for launching an external ACP-hosted agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcpAgentConfig {
    pub agent_id: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub timeout_ms: u64,
}

/// Output produced by one ACP (or fallback subprocess) prompt execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcpTurnResult {
    pub agent_id: String,
    pub mode: AcpTransportMode,
    pub reduced_capability_label: Option<String>,
    pub output_text: String,
    pub cancelled: bool,
    pub elapsed_ms: u64,
    /// Marks all external agent responses as untrusted data (Constitution Art. III.2).
    pub untrusted_data: bool,
}

/// External ACP v1 agent host enforcing host-side permissions & `<= 1 s` cancellation.
#[derive(Debug, Default)]
pub struct AcpClient;

impl AcpClient {
    /// Executes one external agent session prompt with host permission enforcement,
    /// instant `<= 1 s` cancellation + process-tree termination, and automatic
    /// `subprocess/stream-json` fallback (`AC-007-04`, `REQ-007-04` §8).
    pub async fn run_prompt(
        config: &AcpAgentConfig,
        prompt: &str,
        policy: &PermissionPolicy,
        kill_switch: &KillSwitchCoordinator,
        cancel: Option<CancellationSignal>,
    ) -> Result<AcpTurnResult, ServiceError> {
        let eval = policy.evaluate(&ToolCallRequest {
            tool_name: format!("acp::{}", config.agent_id),
            category: ActionCategory::ExternalMcpWrite,
            target_path: None,
            target_url: None,
            exact_command: Some(format!("{} {}", config.command, config.args.join(" "))),
            unified_diff: None,
            diff_render_error: None,
        });
        match eval.decision {
            PermissionDecision::Allow => {}
            PermissionDecision::Prompt | PermissionDecision::Deny => {
                return Err(ServiceError::PermissionDenied(format!(
                    "ACP agent '{}' denied/requires approval: {}",
                    config.agent_id, eval.reason
                )));
            }
        }

        let started = Instant::now();
        let mut cmd = Command::new(&config.command);
        cmd.args(&config.args)
            .envs(&config.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|err| {
            ServiceError::McpTransport(format!("spawn ACP agent '{}': {err}", config.agent_id))
        })?;
        let pid = child.id().unwrap_or(0);
        if pid != 0 {
            kill_switch.register_process(
                SubsystemKind::Agent,
                format!("acp-{}", config.agent_id),
                &config.agent_id,
                pid,
            );
        }

        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| ServiceError::McpTransport("missing ACP stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ServiceError::McpTransport("missing ACP stdout".into()))?;
        let mut reader = BufReader::new(stdout);

        // Send ACP v1 initialize + prompt frames.
        let init_msg = format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "session/initialize",
                "params": { "protocolVersion": ACP_PROTOCOL_VERSION, "prompt": prompt }
            })
        );
        let prompt_msg = format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "session/prompt",
                "params": { "text": prompt }
            })
        );
        let _ = stdin.write_all(init_msg.as_bytes()).await;
        let _ = stdin.write_all(prompt_msg.as_bytes()).await;
        let _ = stdin.flush().await;
        drop(stdin);

        let timeout = Duration::from_millis(config.timeout_ms.clamp(100, 120_000));
        let mut lines = Vec::new();
        let mut cancelled = false;
        let mut cancel_started: Option<Instant> = None;

        let read_res = tokio::time::timeout(timeout, async {
            loop {
                if kill_switch.is_tripped()
                    || cancel
                        .as_ref()
                        .is_some_and(CancellationSignal::is_cancelled)
                {
                    cancelled = true;
                    cancel_started = Some(Instant::now());
                    break;
                }
                let mut buf = String::new();
                tokio::select! {
                    biased;
                    () = async {
                        if let Some(ref c) = cancel {
                            c.cancelled().await;
                        } else {
                            std::future::pending::<()>().await;
                        }
                    } => {
                        cancelled = true;
                        cancel_started = Some(Instant::now());
                        break;
                    }
                    read = reader.read_line(&mut buf) => {
                        match read {
                            Ok(0) => break,
                            Ok(_) => {
                                let trimmed = buf.trim().to_string();
                                if !trimmed.is_empty() {
                                    lines.push(trimmed);
                                }
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        })
        .await;

        if cancelled || read_res.is_err() {
            if pid != 0 {
                let _ = terminate_process_tree(&config.agent_id, pid, 100);
            }
            let _ = child.start_kill();
            let _ = child.wait().await;
            if pid != 0 {
                kill_switch.unregister_process(pid);
            }
            let elapsed = cancel_started.map_or_else(
                || u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                |t| u64::try_from(t.elapsed().as_millis()).unwrap_or(0),
            );
            return Ok(AcpTurnResult {
                agent_id: config.agent_id.clone(),
                mode: AcpTransportMode::AcpV1JsonRpc,
                reduced_capability_label: None,
                output_text: lines.join("\n"),
                cancelled: true,
                elapsed_ms: elapsed,
                untrusted_data: true,
            });
        }

        let _ = child.wait().await;
        if pid != 0 {
            kill_switch.unregister_process(pid);
        }

        // Detect ACP v1 JSON-RPC vs fallback `subprocess/stream-json` (`REQ-007-04` §8).
        let mut saw_acp_rpc = false;
        let mut chunks = Vec::new();
        for line in &lines {
            if let Ok(val) = serde_json::from_str::<Value>(line) {
                if val.get("jsonrpc").and_then(Value::as_str) == Some("2.0") {
                    saw_acp_rpc = true;
                    if let Some(txt) = val
                        .get("result")
                        .and_then(|r| r.get("text"))
                        .and_then(Value::as_str)
                    {
                        chunks.push(txt.to_string());
                    }
                } else if let Some(txt) = val
                    .get("delta")
                    .or_else(|| val.get("text"))
                    .or_else(|| val.get("content"))
                    .and_then(Value::as_str)
                {
                    chunks.push(txt.to_string());
                }
            } else {
                chunks.push(line.clone());
            }
        }

        let (mode, reduced_label) = if saw_acp_rpc {
            (AcpTransportMode::AcpV1JsonRpc, None)
        } else {
            (
                AcpTransportMode::SubprocessStreamJsonFallback,
                Some(
                    "Subprocess stream-json fallback (ACP unavailable; reduced capability)".into(),
                ),
            )
        };

        Ok(AcpTurnResult {
            agent_id: config.agent_id.clone(),
            mode,
            reduced_capability_label: reduced_label,
            output_text: chunks.join(""),
            cancelled: false,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            untrusted_data: true,
        })
    }
}
