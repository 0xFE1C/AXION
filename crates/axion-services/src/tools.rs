//! Unified Tool Registry (`Feature 006`, `Feature 007`, `REQ-007-01`, `REQ-007-02`, `ADR-0008`).
//!
//! Every registered tool declares five mandatory fields: name, validated JSON Schema,
//! permission [`ActionCategory`], bounded timeout, and bounded output cap. Built-in
//! tools cover all ten canonical families (`filesystem`, `search`, `shell`, `git`,
//! `http_fetch`, `browser`, `android`, `ios`, `document`, `skill`), surfacing documented
//! fallbacks for platform tools scheduled in later milestones (`REQ-007-02` §8).

use crate::ServiceError;
use crate::checkpoints::WorkspaceCheckpointManager;
use crate::killswitch::KillSwitchCoordinator;
use crate::sandbox::{SandboxedExecutor, evaluate_and_audit_tool_call};
use axion_core::permissions::{
    ActionCategory, ApprovalPrompt, PermissionDecision, PermissionPolicy, ToolCallRequest,
};
use axion_providers::ir::ToolSpec;
use axion_storage::AxionStore;
use axion_storage::schema::IdBytes;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// Default maximum bytes returned by any native tool output to bound L1 token growth.
pub const DEFAULT_TOOL_OUTPUT_CAP_BYTES: usize = 32 * 1024;

/// Maximum permitted output cap when registering custom or external tools (`REQ-007-01`).
pub const MAX_ALLOWED_TOOL_OUTPUT_BYTES: usize = 1_048_576;

/// Minimum permitted output cap (`REQ-007-01`).
pub const MIN_ALLOWED_TOOL_OUTPUT_BYTES: usize = 64;

/// Default per-tool timeout in milliseconds.
pub const DEFAULT_TOOL_TIMEOUT_MS: u64 = 15_000;

/// Maximum permitted per-tool timeout (`REQ-007-01`).
pub const MAX_ALLOWED_TOOL_TIMEOUT_MS: u64 = 300_000;

/// Maximum JSON Schema depth allowed during tool registration (`AC-007-05`).
pub const MAX_TOOL_SCHEMA_DEPTH: usize = 12;

/// Maximum JSON Schema node count allowed during tool registration (`AC-007-05`).
pub const MAX_TOOL_SCHEMA_NODES: usize = 256;

/// Canonical ten built-in tool families required by `REQ-007-02` / `AC-007-02`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolFamily {
    Filesystem,
    Search,
    Shell,
    Git,
    HttpFetch,
    Browser,
    Android,
    Ios,
    Document,
    Skill,
}

/// Declarative descriptor for a registered tool (`REQ-007-01`, `ADR-0008`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeToolDescriptor {
    pub name: String,
    pub family: ToolFamily,
    pub description: String,
    pub parameters_schema: Value,
    pub category: ActionCategory,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
    /// `false` when a platform tool is deferred/unavailable; `fallback_reason` explains the path forward (`REQ-007-02` §8).
    pub available: bool,
    pub fallback_reason: Option<String>,
}

/// Serializable pending tool call held while paused in `AwaitingApproval`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingToolCall {
    pub tool_call_id: String,
    pub tool_name: String,
    pub arguments_json: String,
    pub request: ToolCallRequest,
}

/// Result of attempting to run a native tool through policy + sandbox + checkpointing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolDispatchOutcome {
    /// Tool executed cleanly and returned untrusted JSON output.
    Executed {
        output_json: String,
        unified_diff: Option<String>,
        checkpoint_id: Option<String>,
        truncated: bool,
    },
    /// Execution paused pending explicit HITL approval (`REQ-008-02`, `AC-008-02`).
    AwaitingApproval {
        prompt: Box<ApprovalPrompt>,
        pending_call: Box<PendingToolCall>,
    },
    /// Execution denied by scoped policy or sandbox confinement.
    Denied { reason: String },
}

/// Validates all five required tool declarations and defends against malicious schemas
/// (`REQ-007-01`, `AC-007-01`, `AC-007-05`, `REQ-007-01` §8).
pub fn validate_tool_descriptor(desc: &NativeToolDescriptor) -> Result<(), ServiceError> {
    let name = desc.name.trim();
    if name.is_empty()
        || name.len() > 128
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
    {
        return Err(ServiceError::PermissionDenied(format!(
            "invalid tool name '{}': must be 1..=128 ASCII identifier characters",
            desc.name
        )));
    }
    if desc.timeout_ms == 0 || desc.timeout_ms > MAX_ALLOWED_TOOL_TIMEOUT_MS {
        return Err(ServiceError::PermissionDenied(format!(
            "tool '{}' timeout_ms={} out of safe bounds (1..={MAX_ALLOWED_TOOL_TIMEOUT_MS}); registration refused",
            desc.name, desc.timeout_ms
        )));
    }
    if desc.max_output_bytes < MIN_ALLOWED_TOOL_OUTPUT_BYTES
        || desc.max_output_bytes > MAX_ALLOWED_TOOL_OUTPUT_BYTES
    {
        return Err(ServiceError::PermissionDenied(format!(
            "tool '{}' max_output_bytes={} out of safe bounds ({MIN_ALLOWED_TOOL_OUTPUT_BYTES}..={MAX_ALLOWED_TOOL_OUTPUT_BYTES}); registration refused",
            desc.name, desc.max_output_bytes
        )));
    }
    validate_json_schema(&desc.name, &desc.parameters_schema)?;
    Ok(())
}

/// Validates a tool's JSON Schema against structural bounds and injection/ref hazards (`AC-007-05`).
pub fn validate_json_schema(tool_name: &str, schema: &Value) -> Result<(), ServiceError> {
    let Some(obj) = schema.as_object() else {
        return Err(ServiceError::PermissionDenied(format!(
            "tool '{tool_name}' schema must be a JSON object"
        )));
    };
    if obj.get("type").and_then(Value::as_str) != Some("object") {
        return Err(ServiceError::PermissionDenied(format!(
            "tool '{tool_name}' schema root must declare \"type\": \"object\""
        )));
    }
    let serialized = serde_json::to_string(schema)
        .map_err(|e| ServiceError::PermissionDenied(format!("schema serialize error: {e}")))?;
    if serialized.len() > 32 * 1024 {
        return Err(ServiceError::PermissionDenied(format!(
            "tool '{tool_name}' schema exceeds 32 KiB safety bound"
        )));
    }

    let mut total_nodes = 0usize;
    fn walk(
        tool_name: &str,
        val: &Value,
        depth: usize,
        total_nodes: &mut usize,
    ) -> Result<(), ServiceError> {
        if depth > MAX_TOOL_SCHEMA_DEPTH {
            return Err(ServiceError::PermissionDenied(format!(
                "tool '{tool_name}' schema exceeds max nesting depth {MAX_TOOL_SCHEMA_DEPTH}"
            )));
        }
        *total_nodes += 1;
        if *total_nodes > MAX_TOOL_SCHEMA_NODES {
            return Err(ServiceError::PermissionDenied(format!(
                "tool '{tool_name}' schema exceeds max node count {MAX_TOOL_SCHEMA_NODES}"
            )));
        }
        match val {
            Value::Object(map) => {
                for (k, v) in map {
                    let kl = k.to_ascii_lowercase();
                    if matches!(kl.as_str(), "__proto__" | "constructor" | "prototype") {
                        return Err(ServiceError::PermissionDenied(format!(
                            "tool '{tool_name}' schema contains forbidden key '{k}'"
                        )));
                    }
                    if k == "$ref"
                        && let Some(target) = v.as_str()
                    {
                        let tl = target.to_ascii_lowercase();
                        if tl.starts_with("http://")
                            || tl.starts_with("https://")
                            || tl.starts_with("file://")
                            || target.contains("..")
                        {
                            return Err(ServiceError::PermissionDenied(format!(
                                "tool '{tool_name}' schema forbids external/traversal $ref '{target}'"
                            )));
                        }
                    }
                    walk(tool_name, v, depth + 1, total_nodes)?;
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    walk(tool_name, item, depth + 1, total_nodes)?;
                }
            }
            Value::String(s) => {
                let sl = s.to_ascii_lowercase();
                if sl.contains("<script") || sl.contains("javascript:") {
                    return Err(ServiceError::PermissionDenied(format!(
                        "tool '{tool_name}' schema string contains forbidden script payload"
                    )));
                }
            }
            _ => {}
        }
        Ok(())
    }

    walk(tool_name, schema, 0, &mut total_nodes)
}

/// Unified workspace tool registry covering all ten built-in tool families (`Feature 007`).
#[derive(Debug, Clone)]
pub struct NativeToolRegistry {
    descriptors: Vec<NativeToolDescriptor>,
    max_output_bytes: usize,
    timeout_ms: u64,
}

impl Default for NativeToolRegistry {
    fn default() -> Self {
        Self::new(DEFAULT_TOOL_TIMEOUT_MS, DEFAULT_TOOL_OUTPUT_CAP_BYTES)
    }
}

impl NativeToolRegistry {
    /// Builds the canonical unified registry across all 10 built-in tool families (`REQ-007-02`).
    #[must_use]
    pub fn new(timeout_ms: u64, max_output_bytes: usize) -> Self {
        let descriptors = vec![
            NativeToolDescriptor {
                name: "fs_read".into(),
                family: ToolFamily::Filesystem,
                description: "Read a UTF-8 file inside the workspace root.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "path": { "type": "string" } },
                    "required": ["path"]
                }),
                category: ActionCategory::ReadWorkspace,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: None,
            },
            NativeToolDescriptor {
                name: "fs_write".into(),
                family: ToolFamily::Filesystem,
                description: "Create or overwrite a UTF-8 file inside the workspace root (checkpointed before write).".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "required": ["path", "content"]
                }),
                category: ActionCategory::WriteWorkspace,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: None,
            },
            NativeToolDescriptor {
                name: "fs_edit".into(),
                family: ToolFamily::Filesystem,
                description: "Replace an exact substring inside a workspace file (checkpointed before edit).".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "old_text": { "type": "string" },
                        "new_text": { "type": "string" }
                    },
                    "required": ["path", "old_text", "new_text"]
                }),
                category: ActionCategory::WriteWorkspace,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: None,
            },
            NativeToolDescriptor {
                name: "search_workspace".into(),
                family: ToolFamily::Search,
                description: "Search UTF-8 workspace files for a literal query string.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "query": { "type": "string" } },
                    "required": ["query"]
                }),
                category: ActionCategory::ReadWorkspace,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: None,
            },
            NativeToolDescriptor {
                name: "shell_exec".into(),
                family: ToolFamily::Shell,
                description: "Run a workspace shell command inside the platform sandbox.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "command": { "type": "string" } },
                    "required": ["command"]
                }),
                category: ActionCategory::BuildTestShell,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: None,
            },
            NativeToolDescriptor {
                name: "git_status".into(),
                family: ToolFamily::Git,
                description: "Return short git working tree status for the workspace.".into(),
                parameters_schema: json!({ "type": "object", "properties": {} }),
                category: ActionCategory::ReadShell,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: None,
            },
            NativeToolDescriptor {
                name: "git_diff".into(),
                family: ToolFamily::Git,
                description: "Return unified git diff for unstaged workspace modifications.".into(),
                parameters_schema: json!({ "type": "object", "properties": {} }),
                category: ActionCategory::ReadShell,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: None,
            },
            NativeToolDescriptor {
                name: "http_fetch".into(),
                family: ToolFamily::HttpFetch,
                description: "Fetch an HTTP(S) resource permitted by the sandbox egress allowlist.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "url": { "type": "string" } },
                    "required": ["url"]
                }),
                category: ActionCategory::BrowserInspect,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: None,
            },
            NativeToolDescriptor {
                name: "browser_inspect".into(),
                family: ToolFamily::Browser,
                description: "Control and inspect a web page via Chromium CDP (navigate, AX tree, screenshots, responsive matrix, flows).".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "url": { "type": "string" } },
                    "required": ["url"]
                }),
                category: ActionCategory::BrowserInspect,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: Some("Fallback: installed Chrome/Edge/Chromium via CDP or Wry no-CDP preview.".into()),
            },
            NativeToolDescriptor {
                name: "android_emulator".into(),
                family: ToolFamily::Android,
                description: "Build, install, and interact with an Android AVD or physical device.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "action": { "type": "string" } },
                    "required": ["action"]
                }),
                category: ActionCategory::MobileRuntime,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: Some("Fallback: software AVD (with speed warning) or physical USB/WiFi QR ADB device.".into()),
            },
            NativeToolDescriptor {
                name: "ios_simulator".into(),
                family: ToolFamily::Ios,
                description: "Control an iOS Simulator locally on macOS or over remote-Mac SSH.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "action": { "type": "string" } },
                    "required": ["action"]
                }),
                category: ActionCategory::MobileRuntime,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: Some("Fallback: remote-Mac SSH bridge, cloud-device MCP, or cross-platform Android/web path.".into()),
            },
            NativeToolDescriptor {
                name: "document_generate".into(),
                family: ToolFamily::Document,
                description: "Generate and surgically edit XLSX, DOCX, PPTX, PDF, or Typst/LaTeX scientific papers.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "format": { "type": "string" } },
                    "required": ["format"]
                }),
                category: ActionCategory::OfficeGenerate,
                timeout_ms,
                max_output_bytes,
                available: true,
                fallback_reason: Some("Fallback: read-only preview + conversion path or Typst offline fallback when TeX/LibreOffice absent.".into()),
            },
            NativeToolDescriptor {
                name: "skill_invoke".into(),
                family: ToolFamily::Skill,
                description: "Execute an approved Agent Skill inside workspace policy boundaries.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "skill_name": { "type": "string" } },
                    "required": ["skill_name"]
                }),
                category: ActionCategory::ExternalMcpWrite,
                timeout_ms,
                max_output_bytes,
                available: false,
                fallback_reason: Some("Agent Skills & marketplace trust gating ship in M8 (Feature 013); fallback: native tools or MCP server.".into()),
            },
        ];
        Self {
            descriptors,
            max_output_bytes,
            timeout_ms,
        }
    }

    /// Registers a validated tool descriptor (`REQ-007-01`, `AC-007-01`, `AC-007-05`, `NFR-007-01`).
    pub fn register_tool(&mut self, desc: NativeToolDescriptor) -> Result<(), ServiceError> {
        validate_tool_descriptor(&desc)?;
        if self.descriptors.iter().any(|d| d.name == desc.name) {
            return Err(ServiceError::PermissionDenied(format!(
                "tool name collision: '{}' is already registered",
                desc.name
            )));
        }
        self.descriptors.push(desc);
        Ok(())
    }

    /// Exports provider-facing [`ToolSpec`] definitions for active tools.
    #[must_use]
    pub fn provider_tool_specs(&self) -> Vec<ToolSpec> {
        self.descriptors
            .iter()
            .filter(|d| d.available)
            .map(|d| ToolSpec {
                name: d.name.clone(),
                description: d.description.clone(),
                input_schema: d.parameters_schema.clone(),
            })
            .collect()
    }

    /// Returns all declared descriptors across all ten families (`AC-007-02`).
    #[must_use]
    pub fn descriptors(&self) -> &[NativeToolDescriptor] {
        &self.descriptors
    }

    /// Evaluates permissions, enforces sandbox boundaries, and executes (or pauses for HITL
    /// approval) one tool call.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch(
        &self,
        store: &AxionStore,
        session_id: IdBytes,
        policy: &PermissionPolicy,
        sandbox: &SandboxedExecutor,
        kill_switch: Option<&KillSwitchCoordinator>,
        tool_call_id: &str,
        tool_name: &str,
        arguments_json: &str,
        bypass_approval: bool,
    ) -> Result<ToolDispatchOutcome, ServiceError> {
        if let Some(desc) = self.descriptors.iter().find(|d| d.name == tool_name)
            && !desc.available
        {
            return Ok(ToolDispatchOutcome::Denied {
                reason: desc
                    .fallback_reason
                    .clone()
                    .unwrap_or_else(|| format!("tool '{tool_name}' is currently unavailable")),
            });
        }

        let args: Value = serde_json::from_str(arguments_json).unwrap_or_else(|_| json!({}));
        let request = self.build_request(sandbox.workspace_root(), tool_name, &args)?;

        if !bypass_approval {
            let eval = evaluate_and_audit_tool_call(store, Some(session_id), policy, &request)?;
            match eval.decision {
                PermissionDecision::Deny => {
                    return Ok(ToolDispatchOutcome::Denied {
                        reason: eval.reason,
                    });
                }
                PermissionDecision::Prompt => {
                    let prompt = ApprovalPrompt::from_request(
                        format!("apr-{tool_call_id}"),
                        &request,
                        &eval,
                    );
                    return Ok(ToolDispatchOutcome::AwaitingApproval {
                        prompt: Box::new(prompt),
                        pending_call: Box::new(PendingToolCall {
                            tool_call_id: tool_call_id.to_string(),
                            tool_name: tool_name.to_string(),
                            arguments_json: arguments_json.to_string(),
                            request,
                        }),
                    });
                }
                PermissionDecision::Allow => {}
            }
        }

        self.execute_authorized(
            store,
            session_id,
            policy,
            sandbox,
            kill_switch,
            tool_name,
            &args,
            &request,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_authorized(
        &self,
        store: &AxionStore,
        session_id: IdBytes,
        policy: &PermissionPolicy,
        sandbox: &SandboxedExecutor,
        kill_switch: Option<&KillSwitchCoordinator>,
        tool_name: &str,
        args: &Value,
        request: &ToolCallRequest,
    ) -> Result<ToolDispatchOutcome, ServiceError> {
        match tool_name {
            "fs_read" => {
                let rel = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                    ServiceError::PermissionDenied("fs_read requires 'path'".into())
                })?;
                let path =
                    sandbox.resolve_confined_path(store, Some(session_id), policy.tier, rel)?;
                let raw = std::fs::read_to_string(&path).map_err(|err| {
                    ServiceError::WorktreeConflict(format!("fs_read '{rel}' failed: {err}"))
                })?;
                let (content, truncated) = cap_utf8(&raw, self.max_output_bytes);
                Ok(ToolDispatchOutcome::Executed {
                    output_json: json!({
                        "untrusted_data": true,
                        "path": rel,
                        "content": content,
                        "truncated": truncated
                    })
                    .to_string(),
                    unified_diff: None,
                    checkpoint_id: None,
                    truncated,
                })
            }
            "search_workspace" => {
                let query = args.get("query").and_then(Value::as_str).ok_or_else(|| {
                    ServiceError::PermissionDenied("search_workspace requires 'query'".into())
                })?;
                let mut hits = Vec::new();
                collect_search_hits(
                    sandbox.workspace_root(),
                    sandbox.workspace_root(),
                    query,
                    &mut hits,
                );
                let joined = hits.join("\n");
                let (content, truncated) = cap_utf8(&joined, self.max_output_bytes);
                Ok(ToolDispatchOutcome::Executed {
                    output_json: json!({
                        "untrusted_data": true,
                        "query": query,
                        "matches": content,
                        "truncated": truncated
                    })
                    .to_string(),
                    unified_diff: None,
                    checkpoint_id: None,
                    truncated,
                })
            }
            "fs_write" => {
                let rel = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                    ServiceError::PermissionDenied("fs_write requires 'path'".into())
                })?;
                let content = args.get("content").and_then(Value::as_str).ok_or_else(|| {
                    ServiceError::PermissionDenied("fs_write requires 'content'".into())
                })?;
                let path =
                    sandbox.resolve_confined_path(store, Some(session_id), policy.tier, rel)?;
                let cp = WorkspaceCheckpointManager::capture_before_mutation(
                    store,
                    session_id,
                    sandbox.workspace_root(),
                    &format!("fs_write {rel}"),
                    &[rel.to_string()],
                )?;
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|err| {
                        ServiceError::WorktreeConflict(format!("create parent dir failed: {err}"))
                    })?;
                }
                std::fs::write(&path, content).map_err(|err| {
                    ServiceError::WorktreeConflict(format!("fs_write '{rel}' failed: {err}"))
                })?;
                Ok(ToolDispatchOutcome::Executed {
                    output_json: json!({
                        "untrusted_data": true,
                        "ok": true,
                        "path": rel,
                        "bytes_written": content.len(),
                        "checkpoint_id": cp.checkpoint_id
                    })
                    .to_string(),
                    unified_diff: request.unified_diff.clone(),
                    checkpoint_id: Some(cp.checkpoint_id),
                    truncated: false,
                })
            }
            "fs_edit" => {
                let rel = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                    ServiceError::PermissionDenied("fs_edit requires 'path'".into())
                })?;
                let old_text = args
                    .get("old_text")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        ServiceError::PermissionDenied("fs_edit requires 'old_text'".into())
                    })?;
                let new_text = args
                    .get("new_text")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        ServiceError::PermissionDenied("fs_edit requires 'new_text'".into())
                    })?;
                let path =
                    sandbox.resolve_confined_path(store, Some(session_id), policy.tier, rel)?;
                let current = std::fs::read_to_string(&path).map_err(|err| {
                    ServiceError::WorktreeConflict(format!("fs_edit read '{rel}' failed: {err}"))
                })?;
                if !current.contains(old_text) {
                    return Ok(ToolDispatchOutcome::Denied {
                        reason: format!("fs_edit target snippet not found in '{rel}'"),
                    });
                }
                let updated = current.replacen(old_text, new_text, 1);
                let diff = build_unified_diff(rel, &current, &updated);
                let cp = WorkspaceCheckpointManager::capture_before_mutation(
                    store,
                    session_id,
                    sandbox.workspace_root(),
                    &format!("fs_edit {rel}"),
                    &[rel.to_string()],
                )?;
                std::fs::write(&path, &updated).map_err(|err| {
                    ServiceError::WorktreeConflict(format!("fs_edit write '{rel}' failed: {err}"))
                })?;
                Ok(ToolDispatchOutcome::Executed {
                    output_json: json!({
                        "untrusted_data": true,
                        "ok": true,
                        "path": rel,
                        "checkpoint_id": cp.checkpoint_id,
                        "unified_diff": diff
                    })
                    .to_string(),
                    unified_diff: Some(diff),
                    checkpoint_id: Some(cp.checkpoint_id),
                    truncated: false,
                })
            }
            "shell_exec" => {
                let command = args.get("command").and_then(Value::as_str).ok_or_else(|| {
                    ServiceError::PermissionDenied("shell_exec requires 'command'".into())
                })?;
                let out = sandbox.execute_shell(
                    store,
                    Some(session_id),
                    policy.tier,
                    command,
                    &BTreeMap::new(),
                    kill_switch,
                    self.timeout_ms,
                )?;
                let (stdout, t1) = cap_utf8(&out.stdout, self.max_output_bytes);
                let (stderr, t2) = cap_utf8(&out.stderr, self.max_output_bytes / 2);
                Ok(ToolDispatchOutcome::Executed {
                    output_json: json!({
                        "untrusted_data": true,
                        "exit_code": out.exit_code,
                        "stdout": stdout,
                        "stderr": stderr,
                        "elapsed_ms": out.elapsed_ms,
                        "sandbox_level": out.guarantee.level,
                        "truncated": t1 || t2
                    })
                    .to_string(),
                    unified_diff: None,
                    checkpoint_id: None,
                    truncated: t1 || t2,
                })
            }
            "git_status" => {
                let out = Command::new("git")
                    .args(["status", "--short"])
                    .current_dir(sandbox.workspace_root())
                    .output()
                    .map_err(|err| {
                        ServiceError::WorktreeConflict(format!("git_status failed: {err}"))
                    })?;
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                let (text, truncated) = cap_utf8(&raw, self.max_output_bytes);
                Ok(ToolDispatchOutcome::Executed {
                    output_json: json!({
                        "untrusted_data": true,
                        "status": text,
                        "truncated": truncated
                    })
                    .to_string(),
                    unified_diff: None,
                    checkpoint_id: None,
                    truncated,
                })
            }
            "git_diff" => {
                let out = Command::new("git")
                    .args(["diff"])
                    .current_dir(sandbox.workspace_root())
                    .output()
                    .map_err(|err| {
                        ServiceError::WorktreeConflict(format!("git_diff failed: {err}"))
                    })?;
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                let (text, truncated) = cap_utf8(&raw, self.max_output_bytes);
                Ok(ToolDispatchOutcome::Executed {
                    output_json: json!({
                        "untrusted_data": true,
                        "diff": text,
                        "truncated": truncated
                    })
                    .to_string(),
                    unified_diff: (!text.is_empty()).then_some(text),
                    checkpoint_id: None,
                    truncated,
                })
            }
            "http_fetch" => {
                let url = args.get("url").and_then(Value::as_str).ok_or_else(|| {
                    ServiceError::PermissionDenied("http_fetch requires 'url'".into())
                })?;
                sandbox.check_egress_url(store, Some(session_id), policy.tier, url)?;
                Ok(ToolDispatchOutcome::Executed {
                    output_json: json!({
                        "untrusted_data": true,
                        "url": url,
                        "egress_allowed": true
                    })
                    .to_string(),
                    unified_diff: None,
                    checkpoint_id: None,
                    truncated: false,
                })
            }
            unknown => Ok(ToolDispatchOutcome::Denied {
                reason: format!("unknown native tool '{unknown}'"),
            }),
        }
    }

    fn build_request(
        &self,
        workspace_root: &Path,
        tool_name: &str,
        args: &Value,
    ) -> Result<ToolCallRequest, ServiceError> {
        let desc_category = self
            .descriptors
            .iter()
            .find(|d| d.name == tool_name)
            .map_or(ActionCategory::ExternalMcpWrite, |d| d.category);

        match tool_name {
            "fs_read" => Ok(ToolCallRequest {
                tool_name: tool_name.into(),
                category: ActionCategory::ReadWorkspace,
                target_path: args.get("path").and_then(Value::as_str).map(str::to_string),
                target_url: None,
                exact_command: None,
                unified_diff: None,
                diff_render_error: None,
            }),
            "fs_write" => {
                let rel = args
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let new_content = args
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let old_content =
                    std::fs::read_to_string(workspace_root.join(&rel)).unwrap_or_default();
                let diff = build_unified_diff(&rel, &old_content, new_content);
                Ok(ToolCallRequest {
                    tool_name: tool_name.into(),
                    category: ActionCategory::WriteWorkspace,
                    target_path: Some(rel),
                    target_url: None,
                    exact_command: None,
                    unified_diff: Some(diff),
                    diff_render_error: None,
                })
            }
            "fs_edit" => {
                let rel = args
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let old_snippet = args
                    .get("old_text")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let new_snippet = args
                    .get("new_text")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let current =
                    std::fs::read_to_string(workspace_root.join(&rel)).unwrap_or_default();
                let updated = current.replacen(old_snippet, new_snippet, 1);
                let diff = build_unified_diff(&rel, &current, &updated);
                Ok(ToolCallRequest {
                    tool_name: tool_name.into(),
                    category: ActionCategory::WriteWorkspace,
                    target_path: Some(rel),
                    target_url: None,
                    exact_command: None,
                    unified_diff: Some(diff),
                    diff_render_error: None,
                })
            }
            "shell_exec" => {
                let cmd = args
                    .get("command")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let category = if is_destructive_shell_command(&cmd) {
                    ActionCategory::DestructiveShell
                } else {
                    ActionCategory::BuildTestShell
                };
                Ok(ToolCallRequest {
                    tool_name: tool_name.into(),
                    category,
                    target_path: None,
                    target_url: None,
                    exact_command: Some(cmd),
                    unified_diff: None,
                    diff_render_error: None,
                })
            }
            _ => Ok(ToolCallRequest {
                tool_name: tool_name.into(),
                category: desc_category,
                target_path: args.get("path").and_then(Value::as_str).map(str::to_string),
                target_url: args.get("url").and_then(Value::as_str).map(str::to_string),
                exact_command: args
                    .get("command")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                unified_diff: None,
                diff_render_error: None,
            }),
        }
    }
}

/// Builds a concise, deterministic unified diff preview for approval banners and transcript cards.
#[must_use]
pub fn build_unified_diff(rel_path: &str, before: &str, after: &str) -> String {
    let old_lines: Vec<&str> = before.lines().collect();
    let new_lines: Vec<&str> = after.lines().collect();
    let mut out = format!(
        "--- a/{rel_path}\n+++ b/{rel_path}\n@@ -1,{} +1,{} @@\n",
        old_lines.len(),
        new_lines.len()
    );
    let max_len = old_lines.len().max(new_lines.len());
    for i in 0..max_len {
        match (old_lines.get(i), new_lines.get(i)) {
            (Some(a), Some(b)) if a == b => {
                out.push(' ');
                out.push_str(a);
                out.push('\n');
            }
            (Some(a), Some(b)) => {
                out.push('-');
                out.push_str(a);
                out.push('\n');
                out.push('+');
                out.push_str(b);
                out.push('\n');
            }
            (Some(a), None) => {
                out.push('-');
                out.push_str(a);
                out.push('\n');
            }
            (None, Some(b)) => {
                out.push('+');
                out.push_str(b);
                out.push('\n');
            }
            (None, None) => {}
        }
    }
    out
}

/// Deterministically truncates `input` at a UTF-8 boundary and appends a clear label (`NFR-007-02`).
#[must_use]
pub fn cap_utf8(input: &str, max_bytes: usize) -> (String, bool) {
    if input.len() <= max_bytes {
        return (input.to_string(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    (
        format!(
            "{}...[truncated: {} bytes -> {} bytes]",
            &input[..end],
            input.len(),
            end
        ),
        true,
    )
}

fn collect_search_hits(root: &Path, dir: &Path, query: &str, hits: &mut Vec<String>) {
    if hits.len() >= 100 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name == ".git" || name == "target" {
            continue;
        }
        if path.is_dir() {
            collect_search_hits(root, &path, query, hits);
        } else if path.is_file()
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            for (idx, line) in text.lines().enumerate() {
                if line.contains(query) {
                    hits.push(format!("{rel}:{}: {}", idx + 1, line.trim()));
                    if hits.len() >= 100 {
                        return;
                    }
                }
            }
        }
    }
}

fn is_destructive_shell_command(cmd: &str) -> bool {
    let lower = cmd.to_ascii_lowercase();
    [
        "rm -rf",
        "rm -fr",
        "git reset --hard",
        "git push",
        "git clean -fd",
        "del /f",
        "rmdir /s",
        "chmod 777",
    ]
    .iter()
    .any(|p| lower.contains(p))
}
