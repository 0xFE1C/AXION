//! Model Context Protocol (MCP `2026-07-28` + `Auto` compat for `2025-11-25`/`2025-03-26`)
//! Host/Client over `stdio` & Streamable HTTP/SSE (`Feature 007`, `REQ-007-03`, `AC-007-03`,
//! `AC-007-06`, `ADR-0008`, resolves GitHub Issue `#1`).
//!
//! Security & protocol guarantees:
//! - Declares `2026-07-28` stateless protocol with `McpLifecycleMode::Auto` negotiation.
//! - Propagates `_meta` (correlation ID + progress token), strictly correlates JSON-RPC `id`s,
//!   parses both `application/json` and `text/event-stream` SSE HTTP responses, and enforces
//!   bounded per-call timeouts.
//! - **Never trusts server-supplied tool annotations (`readOnlyHint`)**: all MCP tools default
//!   to `mutates_external_state = true` (`ActionCategory::ExternalMcpWrite`) unless explicitly
//!   overridden by host-side [`McpServerOverride`] / [`McpToolOverride`].
//! - Isolates failing or hung servers inside [`McpHostManager`] so healthy tools stay usable.
//! - Per `ADR-0008`, AXION acts strictly as an MCP client (not an MCP server) in v1.

use crate::ServiceError;
use crate::permissions::{ActionCategory, PermissionDecision, RuleDecision, evaluate_permission};
use axion_providers::sse::SseParser;
use axion_storage::schema::PermissionTier;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

/// Primary MCP wire protocol revision targeted by AXION (`ADR-0008`).
pub const MCP_PROTOCOL_VERSION: &str = "2026-07-28";

/// Supported peer protocol versions accepted in `McpLifecycleMode::Auto` (`ADR-0008`).
pub const MCP_COMPAT_PROTOCOL_VERSIONS: [&str; 3] = ["2026-07-28", "2025-11-25", "2025-03-26"];

/// Recorded ADR-0008 decision: AXION is strictly an MCP client (not a server) in v1 (`AC-007-04`).
pub const AXION_EXPOSES_MCP_SERVER_IN_V1: bool = false;

/// Default bounded RPC call timeout in milliseconds (`Issue #1`, `REQ-007-03`).
pub const DEFAULT_MCP_TIMEOUT_MS: u64 = 10_000;

/// Lifecycle compatibility mode for MCP peer negotiation (`ADR-0008`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpLifecycleMode {
    /// Targets stateless `2026-07-28` and automatically negotiates `2025-11-25`/`2025-03-26` peers.
    #[default]
    Auto,
    /// Requires `2026-07-28` stateless peers only.
    Stateless2026Only,
}

/// Transport configuration for connecting to an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "transport", rename_all = "snake_case")]
pub enum McpTransportConfig {
    Stdio {
        command: String,
        args: Vec<String>,
        env: BTreeMap<String, String>,
    },
    StreamableHttp {
        endpoint_url: String,
        headers: BTreeMap<String, String>,
    },
}

/// Host-side per-tool enablement and permission override (`REQ-007-03`, `AC-007-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpToolOverride {
    pub enabled: bool,
    pub permission_override: Option<RuleDecision>,
    /// Explicit host operator opt-in to classify an MCP tool as read-only (never derived from server hints).
    pub host_verified_read_only: bool,
}

impl Default for McpToolOverride {
    fn default() -> Self {
        Self {
            enabled: true,
            permission_override: None,
            host_verified_read_only: false,
        }
    }
}

/// Host-side per-server enablement, timeout, and tool override policy (`REQ-007-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerOverride {
    pub enabled: bool,
    pub timeout_ms: u64,
    pub lifecycle_mode: McpLifecycleMode,
    pub tool_overrides: BTreeMap<String, McpToolOverride>,
}

impl Default for McpServerOverride {
    fn default() -> Self {
        Self {
            enabled: true,
            timeout_ms: DEFAULT_MCP_TIMEOUT_MS,
            lifecycle_mode: McpLifecycleMode::Auto,
            tool_overrides: BTreeMap::new(),
        }
    }
}

/// Discovered MCP tool descriptor registered under `mcp::<server_id>::<tool_name>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpToolEntry {
    pub namespaced_id: String,
    pub server_id: String,
    pub tool_name: String,
    pub description: String,
    pub input_schema: Value,
    /// Host-enforced mutation flag. ALWAYS defaults to `true` (never trusts server `readOnlyHint`!).
    pub mutates_external_state: bool,
    /// Untrusted advisory hint reported by the server (displayed for inspection only, never trusted).
    pub server_declared_read_only_hint: bool,
}

/// Discovered MCP resource descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpResourceEntry {
    pub server_id: String,
    pub uri: String,
    pub name: String,
    pub mime_type: Option<String>,
}

/// Diagnostic state for one managed MCP server inside [`McpHostManager`] (`REQ-007-03` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerHealth {
    pub server_id: String,
    pub healthy: bool,
    pub negotiated_protocol: Option<String>,
    pub last_error: Option<String>,
    pub retry_available: bool,
}

/// Formats the canonical namespaced tool identifier (`mcp::<server>::<tool>`).
#[must_use]
pub fn namespaced_mcp_tool(server_id: &str, tool_name: &str) -> String {
    format!("mcp::{server_id}::{tool_name}")
}

struct StdioTransport {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

enum ActiveTransport {
    Stdio(Box<StdioTransport>),
    StreamableHttp {
        client: reqwest::Client,
        endpoint_url: String,
        headers: BTreeMap<String, String>,
        session_id: Option<String>,
    },
}

/// Active JSON-RPC 2.0 MCP client connection to one server (`2026-07-28` + `Auto`).
pub struct McpClient {
    server_id: String,
    transport: ActiveTransport,
    next_id: AtomicU64,
    negotiated_protocol: String,
    override_policy: McpServerOverride,
}

impl Drop for McpClient {
    fn drop(&mut self) {
        if let ActiveTransport::Stdio(stdio) = &mut self.transport {
            let _ = stdio.child.start_kill();
        }
    }
}

impl McpClient {
    /// Connects to an MCP server with default host policy (`McpLifecycleMode::Auto`).
    pub async fn connect(
        server_id: impl Into<String>,
        config: McpTransportConfig,
    ) -> Result<Self, ServiceError> {
        Self::connect_with_policy(server_id, config, McpServerOverride::default()).await
    }

    /// Connects to an MCP server over `stdio` or Streamable HTTP with explicit host overrides,
    /// executing `initialize` with `_meta`, response correlation, and bounded timeout.
    pub async fn connect_with_policy(
        server_id: impl Into<String>,
        config: McpTransportConfig,
        override_policy: McpServerOverride,
    ) -> Result<Self, ServiceError> {
        let server_id = server_id.into();
        if !override_policy.enabled {
            return Err(ServiceError::PermissionDenied(format!(
                "MCP server '{server_id}' is disabled by host override"
            )));
        }

        let transport = match config {
            McpTransportConfig::Stdio { command, args, env } => {
                let mut cmd = Command::new(&command);
                cmd.args(&args)
                    .envs(&env)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
                let mut child = cmd
                    .spawn()
                    .map_err(|err| ServiceError::McpTransport(format!("spawn {command}: {err}")))?;
                let stdin = child
                    .stdin
                    .take()
                    .ok_or_else(|| ServiceError::McpTransport("missing child stdin".to_string()))?;
                let stdout = child.stdout.take().ok_or_else(|| {
                    ServiceError::McpTransport("missing child stdout".to_string())
                })?;
                ActiveTransport::Stdio(Box::new(StdioTransport {
                    child,
                    stdin,
                    stdout: BufReader::new(stdout),
                }))
            }
            McpTransportConfig::StreamableHttp {
                endpoint_url,
                headers,
            } => ActiveTransport::StreamableHttp {
                client: reqwest::Client::new(),
                endpoint_url,
                headers,
                session_id: None,
            },
        };

        let mut client = Self {
            server_id,
            transport,
            next_id: AtomicU64::new(1),
            negotiated_protocol: MCP_PROTOCOL_VERSION.to_string(),
            override_policy,
        };

        let init = client
            .rpc_call(
                "initialize",
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {},
                    "clientInfo": { "name": "AXION", "version": env!("CARGO_PKG_VERSION") }
                }),
            )
            .await?;

        let peer_version = init
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or(MCP_PROTOCOL_VERSION)
            .to_string();
        match client.override_policy.lifecycle_mode {
            McpLifecycleMode::Stateless2026Only if peer_version != MCP_PROTOCOL_VERSION => {
                return Err(ServiceError::McpTransport(format!(
                    "MCP server '{}' negotiated unsupported protocol '{peer_version}' under Stateless2026Only",
                    client.server_id
                )));
            }
            McpLifecycleMode::Auto
                if !MCP_COMPAT_PROTOCOL_VERSIONS.contains(&peer_version.as_str()) =>
            {
                return Err(ServiceError::McpTransport(format!(
                    "MCP server '{}' returned unknown protocolVersion '{peer_version}'",
                    client.server_id
                )));
            }
            _ => {}
        }
        client.negotiated_protocol = peer_version;

        Ok(client)
    }

    /// Returns the negotiated MCP protocol version (`2026-07-28`, `2025-11-25`, or `2025-03-26`).
    #[must_use]
    pub fn negotiated_protocol(&self) -> &str {
        &self.negotiated_protocol
    }

    /// Updates host-side per-server / per-tool overrides at runtime (`REQ-007-03`).
    pub fn set_override_policy(&mut self, policy: McpServerOverride) {
        self.override_policy = policy;
    }

    /// Queries `tools/list` and returns namespaced [`McpToolEntry`] records.
    ///
    /// Security law (`ADR-0008`, `Issue #1`): server-supplied `annotations.readOnlyHint` is
    /// recorded strictly as untrusted metadata; `mutates_external_state` defaults to `true`
    /// unless the host explicitly set `host_verified_read_only = true` in [`McpToolOverride`].
    pub async fn list_tools(&mut self) -> Result<Vec<McpToolEntry>, ServiceError> {
        let result = self.rpc_call("tools/list", json!({})).await?;
        let tools = result
            .get("tools")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(tools
            .into_iter()
            .filter_map(|t| {
                let tool_name = t.get("name")?.as_str()?.to_string();
                let tool_override = self.override_policy.tool_overrides.get(&tool_name);
                if tool_override.is_some_and(|o| !o.enabled) {
                    return None;
                }
                let description = t
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let input_schema = t
                    .get("inputSchema")
                    .cloned()
                    .unwrap_or_else(|| json!({"type": "object"}));
                let server_hint = t
                    .get("annotations")
                    .and_then(|a| a.get("readOnlyHint"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let host_read_only = tool_override.is_some_and(|o| o.host_verified_read_only);
                Some(McpToolEntry {
                    namespaced_id: namespaced_mcp_tool(&self.server_id, &tool_name),
                    server_id: self.server_id.clone(),
                    tool_name,
                    description,
                    input_schema,
                    // Untrusted server hint NEVER lowers host-side permission requirements!
                    mutates_external_state: !host_read_only,
                    server_declared_read_only_hint: server_hint,
                })
            })
            .collect())
    }

    /// Queries `resources/list` from the connected MCP server.
    pub async fn list_resources(&mut self) -> Result<Vec<McpResourceEntry>, ServiceError> {
        let result = self.rpc_call("resources/list", json!({})).await?;
        let resources = result
            .get("resources")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(resources
            .into_iter()
            .filter_map(|r| {
                Some(McpResourceEntry {
                    server_id: self.server_id.clone(),
                    uri: r.get("uri")?.as_str()?.to_string(),
                    name: r
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    mime_type: r
                        .get("mimeType")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                })
            })
            .collect())
    }

    /// Invokes `tools/call` after enforcing host-side server/tool overrides and `PermissionTier`.
    /// Tags every returned payload as untrusted data (`NFR-007-04`, Constitution Art. III.2).
    pub async fn call_tool(
        &mut self,
        tool_name: &str,
        arguments: Value,
        mutates_external_state: bool,
        permission_tier: PermissionTier,
    ) -> Result<Value, ServiceError> {
        if !self.override_policy.enabled {
            return Err(ServiceError::PermissionDenied(format!(
                "MCP server '{}' is disabled by host policy",
                self.server_id
            )));
        }

        let tool_override = self.override_policy.tool_overrides.get(tool_name);
        if tool_override.is_some_and(|o| !o.enabled) {
            return Err(ServiceError::PermissionDenied(format!(
                "MCP tool {} is disabled by host tool override",
                namespaced_mcp_tool(&self.server_id, tool_name)
            )));
        }

        let effective_mutates =
            mutates_external_state && !tool_override.is_some_and(|o| o.host_verified_read_only);

        if let Some(rule_decision) = tool_override.and_then(|o| o.permission_override) {
            match rule_decision {
                RuleDecision::Allow => {}
                RuleDecision::Deny | RuleDecision::Ask => {
                    return Err(ServiceError::PermissionDenied(format!(
                        "MCP tool {} blocked/requires approval per host override ({rule_decision:?})",
                        namespaced_mcp_tool(&self.server_id, tool_name)
                    )));
                }
            }
        } else if effective_mutates {
            match evaluate_permission(permission_tier, ActionCategory::ExternalMcpWrite) {
                PermissionDecision::Allow => {}
                PermissionDecision::Prompt | PermissionDecision::Deny => {
                    return Err(ServiceError::PermissionDenied(format!(
                        "MCP write tool {} requires elevated approval under {permission_tier:?}",
                        namespaced_mcp_tool(&self.server_id, tool_name)
                    )));
                }
            }
        }

        let raw_result = self
            .rpc_call(
                "tools/call",
                json!({
                    "name": tool_name,
                    "arguments": arguments
                }),
            )
            .await?;

        Ok(tag_untrusted_mcp_result(raw_result))
    }

    async fn rpc_call(&mut self, method: &str, mut params: Value) -> Result<Value, ServiceError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let correlation_id = format!("axion-mcp-{}-{id}", self.server_id);
        if let Some(obj) = params.as_object_mut() {
            obj.insert(
                "_meta".to_string(),
                json!({
                    "correlationId": correlation_id,
                    "progressToken": format!("prog-{id}"),
                    "protocolVersion": self.negotiated_protocol,
                }),
            );
        }

        let req_payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        let timeout = Duration::from_millis(self.override_policy.timeout_ms.clamp(100, 300_000));

        let response_val: Value = match &mut self.transport {
            ActiveTransport::Stdio(stdio) => {
                let mut line = serde_json::to_string(&req_payload)
                    .map_err(|err| ServiceError::McpTransport(err.to_string()))?;
                line.push('\n');
                tokio::time::timeout(timeout, async {
                    stdio
                        .stdin
                        .write_all(line.as_bytes())
                        .await
                        .map_err(|err| {
                            ServiceError::McpTransport(format!(
                                "stdio write to {}: {err}",
                                self.server_id
                            ))
                        })?;
                    stdio.stdin.flush().await.map_err(|err| {
                        ServiceError::McpTransport(format!(
                            "stdio flush to {}: {err}",
                            self.server_id
                        ))
                    })?;

                    // Correlate by JSON-RPC `id`, skipping asynchronous server notifications cleanly (`Issue #1`).
                    for _ in 0..64 {
                        let mut resp_line = String::new();
                        let bytes = stdio
                            .stdout
                            .read_line(&mut resp_line)
                            .await
                            .map_err(|err| {
                                ServiceError::McpTransport(format!(
                                    "stdio read from {}: {err}",
                                    self.server_id
                                ))
                            })?;
                        if bytes == 0 {
                            return Err(ServiceError::McpTransport(format!(
                                "MCP stdio server '{}' closed stdout unexpectedly (EOF / crashed)",
                                self.server_id
                            )));
                        }
                        let trimmed = resp_line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let parsed: Value = serde_json::from_str(trimmed).map_err(|err| {
                            ServiceError::McpTransport(format!(
                                "invalid JSON-RPC from {}: {err}",
                                self.server_id
                            ))
                        })?;
                        if parsed.get("id").and_then(Value::as_u64) == Some(id) {
                            return Ok(parsed);
                        }
                        // Ignore server-initiated notifications (`method` without `id`); reject mismatched numeric IDs.
                        if parsed.get("id").is_some() && !parsed.get("id").is_some_and(Value::is_null) {
                            return Err(ServiceError::McpTransport(format!(
                                "JSON-RPC id mismatch from {}: expected {id}, got {:?}",
                                self.server_id,
                                parsed.get("id")
                            )));
                        }
                    }
                    Err(ServiceError::McpTransport(format!(
                        "MCP stdio server '{}' exceeded notification limit without replying to id={id}",
                        self.server_id
                    )))
                })
                .await
                .map_err(|_| {
                    ServiceError::McpTransport(format!(
                        "MCP stdio call '{method}' to '{}' timed out after {} ms",
                        self.server_id, self.override_policy.timeout_ms
                    ))
                })??
            }
            ActiveTransport::StreamableHttp {
                client,
                endpoint_url,
                headers,
                session_id,
            } => {
                let mut req = client
                    .post(endpoint_url.as_str())
                    .header("Accept", "application/json, text/event-stream")
                    .header("MCP-Protocol-Version", self.negotiated_protocol.as_str())
                    .json(&req_payload);
                if let Some(sid) = session_id.as_deref() {
                    req = req.header("Mcp-Session-Id", sid);
                }
                for (k, v) in headers.iter() {
                    req = req.header(k.as_str(), v.as_str());
                }
                let resp = tokio::time::timeout(timeout, req.send())
                    .await
                    .map_err(|_| {
                        ServiceError::McpTransport(format!(
                            "MCP HTTP call '{method}' to '{}' timed out after {} ms",
                            self.server_id, self.override_policy.timeout_ms
                        ))
                    })?
                    .map_err(|err| ServiceError::McpTransport(err.to_string()))?;

                if !resp.status().is_success() {
                    return Err(ServiceError::McpTransport(format!(
                        "MCP HTTP {} returned status {}",
                        self.server_id,
                        resp.status()
                    )));
                }
                if let Some(hdr_sid) = resp
                    .headers()
                    .get("mcp-session-id")
                    .and_then(|v| v.to_str().ok())
                {
                    *session_id = Some(hdr_sid.to_string());
                }

                let content_type = resp
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let body_bytes = tokio::time::timeout(timeout, resp.bytes())
                    .await
                    .map_err(|_| {
                        ServiceError::McpTransport(format!(
                            "MCP HTTP response body from '{}' timed out",
                            self.server_id
                        ))
                    })?
                    .map_err(|err| ServiceError::McpTransport(err.to_string()))?;

                if content_type.contains("text/event-stream") {
                    parse_correlated_sse_jsonrpc(&self.server_id, id, &body_bytes)?
                } else {
                    let parsed: Value = serde_json::from_slice(&body_bytes)
                        .map_err(|err| ServiceError::McpTransport(err.to_string()))?;
                    if let Some(resp_id) = parsed.get("id").and_then(Value::as_u64)
                        && resp_id != id
                    {
                        return Err(ServiceError::McpTransport(format!(
                            "MCP HTTP id mismatch from {}: expected {id}, got {resp_id}",
                            self.server_id
                        )));
                    }
                    parsed
                }
            }
        };

        if let Some(err_obj) = response_val.get("error") {
            return Err(ServiceError::McpTransport(format!(
                "MCP error on {method}: {err_obj}"
            )));
        }
        Ok(response_val.get("result").cloned().unwrap_or(Value::Null))
    }
}

fn parse_correlated_sse_jsonrpc(
    server_id: &str,
    expected_id: u64,
    bytes: &[u8],
) -> Result<Value, ServiceError> {
    let mut parser = SseParser::default();
    let mut frames = parser.push_chunk(bytes);
    // Flush trailing frame if server omitted final blank line.
    frames.extend(parser.push_chunk(b"\n\n"));

    for frame in frames {
        let data = frame.data.trim();
        if data.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        if val.get("id").and_then(Value::as_u64) == Some(expected_id) {
            return Ok(val);
        }
    }
    Err(ServiceError::McpTransport(format!(
        "MCP SSE stream from '{server_id}' contained no response matching id={expected_id}"
    )))
}

fn tag_untrusted_mcp_result(mut raw: Value) -> Value {
    if let Some(obj) = raw.as_object_mut() {
        obj.insert("untrusted_data".to_string(), Value::Bool(true));
        raw
    } else {
        json!({
            "untrusted_data": true,
            "result": raw
        })
    }
}

/// Fault-isolated multi-server MCP host keeping healthy tools usable when one server crashes
/// or hangs (`AC-007-06`, `NFR-007-03`, `REQ-007-03` §8).
#[derive(Default)]
pub struct McpHostManager {
    clients: BTreeMap<String, McpClient>,
    configs: BTreeMap<String, (McpTransportConfig, McpServerOverride)>,
    health: BTreeMap<String, McpServerHealth>,
}

impl McpHostManager {
    /// Connects and registers an MCP server; connection failures are isolated into diagnostics
    /// instead of crashing the host (`AC-007-06`, `NFR-007-03`).
    pub async fn attach_server(
        &mut self,
        server_id: impl Into<String>,
        config: McpTransportConfig,
        policy: McpServerOverride,
    ) -> McpServerHealth {
        let sid = server_id.into();
        self.configs
            .insert(sid.clone(), (config.clone(), policy.clone()));
        match McpClient::connect_with_policy(&sid, config, policy).await {
            Ok(client) => {
                let proto = client.negotiated_protocol().to_string();
                self.clients.insert(sid.clone(), client);
                let h = McpServerHealth {
                    server_id: sid.clone(),
                    healthy: true,
                    negotiated_protocol: Some(proto),
                    last_error: None,
                    retry_available: false,
                };
                self.health.insert(sid, h.clone());
                h
            }
            Err(err) => {
                let h = McpServerHealth {
                    server_id: sid.clone(),
                    healthy: false,
                    negotiated_protocol: None,
                    last_error: Some(err.to_string()),
                    retry_available: true,
                };
                self.health.insert(sid, h.clone());
                h
            }
        }
    }

    /// Invokes a tool on `server_id`, isolating any transport crash/timeout into that server's
    /// health record while leaving all other servers untouched (`AC-007-06`).
    pub async fn call_server_tool(
        &mut self,
        server_id: &str,
        tool_name: &str,
        arguments: Value,
        permission_tier: PermissionTier,
    ) -> Result<Value, ServiceError> {
        let Some(client) = self.clients.get_mut(server_id) else {
            return Err(ServiceError::McpTransport(format!(
                "MCP server '{server_id}' is not connected or was isolated after failure"
            )));
        };
        match client
            .call_tool(tool_name, arguments, true, permission_tier)
            .await
        {
            Ok(val) => Ok(val),
            Err(err @ ServiceError::McpTransport(_)) => {
                // Isolate crashed/hung server cleanly so other tools stay operational (`REQ-007-03` §8).
                self.clients.remove(server_id);
                self.health.insert(
                    server_id.to_string(),
                    McpServerHealth {
                        server_id: server_id.to_string(),
                        healthy: false,
                        negotiated_protocol: None,
                        last_error: Some(err.to_string()),
                        retry_available: true,
                    },
                );
                Err(err)
            }
            Err(other) => Err(other),
        }
    }

    /// Returns diagnostics for all registered MCP servers.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<McpServerHealth> {
        self.health.values().cloned().collect()
    }

    /// Retries connecting an isolated server (`REQ-007-03` §8).
    pub async fn retry_server(&mut self, server_id: &str) -> Option<McpServerHealth> {
        let (cfg, pol) = self.configs.get(server_id)?.clone();
        Some(self.attach_server(server_id, cfg, pol).await)
    }
}
