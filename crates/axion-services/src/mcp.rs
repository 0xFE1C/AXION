//! Model Context Protocol (MCP 2025-03-26) Host/Client over `stdio` & Streamable HTTP (`T018`).
//!
//! Registers discovered tools strictly under `mcp::<server_id>::<tool_name>`, enforces
//! `PermissionTier` (`INV-010`), and maps crashed child transports cleanly to
//! `AXION_ERR_MCP_TRANSPORT`.

use crate::ServiceError;
use crate::permissions::{ActionCategory, PermissionDecision, evaluate_permission};
use axion_storage::schema::PermissionTier;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

/// MCP wire protocol version declared during `initialize` (`api.yaml` Section C).
pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";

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

/// Discovered MCP tool descriptor registered under `mcp::<server_id>::<tool_name>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpToolEntry {
    pub namespaced_id: String,
    pub server_id: String,
    pub tool_name: String,
    pub description: String,
    pub input_schema: Value,
    pub mutates_external_state: bool,
}

/// Discovered MCP resource descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpResourceEntry {
    pub server_id: String,
    pub uri: String,
    pub name: String,
    pub mime_type: Option<String>,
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
    },
}

/// Active JSON-RPC 2.0 MCP client connection to one server.
pub struct McpClient {
    server_id: String,
    transport: ActiveTransport,
    next_id: AtomicU64,
}

impl Drop for McpClient {
    fn drop(&mut self) {
        if let ActiveTransport::Stdio(stdio) = &mut self.transport {
            let _ = stdio.child.start_kill();
        }
    }
}

impl McpClient {
    /// Connects to an MCP server over `stdio` or Streamable HTTP and executes `initialize`.
    pub async fn connect(
        server_id: impl Into<String>,
        config: McpTransportConfig,
    ) -> Result<Self, ServiceError> {
        let server_id = server_id.into();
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
            },
        };

        let mut client = Self {
            server_id,
            transport,
            next_id: AtomicU64::new(1),
        };

        let _init = client
            .rpc_call(
                "initialize",
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {},
                    "clientInfo": { "name": "AXION", "version": env!("CARGO_PKG_VERSION") }
                }),
            )
            .await?;

        Ok(client)
    }

    /// Queries `tools/list` and returns namespaced [`McpToolEntry`] records.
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
                let description = t
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let input_schema = t
                    .get("inputSchema")
                    .cloned()
                    .unwrap_or_else(|| json!({"type": "object"}));
                let read_only = t
                    .get("annotations")
                    .and_then(|a| a.get("readOnlyHint"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                Some(McpToolEntry {
                    namespaced_id: namespaced_mcp_tool(&self.server_id, &tool_name),
                    server_id: self.server_id.clone(),
                    tool_name,
                    description,
                    input_schema,
                    mutates_external_state: !read_only,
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

    /// Invokes `tools/call` after enforcing core-side `PermissionTier` (`INV-010`).
    pub async fn call_tool(
        &mut self,
        tool_name: &str,
        arguments: Value,
        mutates_external_state: bool,
        permission_tier: PermissionTier,
    ) -> Result<Value, ServiceError> {
        if mutates_external_state {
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

        self.rpc_call(
            "tools/call",
            json!({
                "name": tool_name,
                "arguments": arguments
            }),
        )
        .await
    }

    async fn rpc_call(&mut self, method: &str, params: Value) -> Result<Value, ServiceError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req_payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });

        let response_val: Value = match &mut self.transport {
            ActiveTransport::Stdio(stdio) => {
                let mut line = serde_json::to_string(&req_payload)
                    .map_err(|err| ServiceError::McpTransport(err.to_string()))?;
                line.push('\n');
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
                    ServiceError::McpTransport(format!("stdio flush to {}: {err}", self.server_id))
                })?;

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
                serde_json::from_str(&resp_line).map_err(|err| {
                    ServiceError::McpTransport(format!(
                        "invalid JSON-RPC from {}: {err}",
                        self.server_id
                    ))
                })?
            }
            ActiveTransport::StreamableHttp {
                client,
                endpoint_url,
                headers,
            } => {
                let mut req = client.post(endpoint_url.as_str()).json(&req_payload);
                for (k, v) in headers.iter() {
                    req = req.header(k.as_str(), v.as_str());
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|err| ServiceError::McpTransport(err.to_string()))?;
                if !resp.status().is_success() {
                    return Err(ServiceError::McpTransport(format!(
                        "MCP HTTP {} returned status {}",
                        self.server_id,
                        resp.status()
                    )));
                }
                resp.json::<Value>()
                    .await
                    .map_err(|err| ServiceError::McpTransport(err.to_string()))?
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
