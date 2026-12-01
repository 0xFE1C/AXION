//! Native Workspace Tool Registry (`fs_read`, `fs_write`, `fs_edit`, `shell_exec`,
//! `git_status`, `git_diff`) (`Feature 006`, `ADR-0008`, `ADR-0009`).
//!
//! Every tool declares name, JSON Schema, [`ActionCategory`], timeout, and output size cap.
//! Every invocation is gated by [`PermissionPolicy`], confined by [`SandboxedExecutor`],
//! checkpointed before mutation via [`WorkspaceCheckpointManager`], and returns untrusted
//! data payloads (Constitution Art. III.2).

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

/// Default per-tool shell timeout in milliseconds.
pub const DEFAULT_TOOL_TIMEOUT_MS: u64 = 15_000;

/// Declarative descriptor for a native workspace tool (`ADR-0008`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeToolDescriptor {
    pub name: String,
    pub description: String,
    pub parameters_schema: Value,
    pub category: ActionCategory,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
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

/// Native workspace tool registry for M2 (`fs`, `shell`, `git`).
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
    /// Builds the canonical M2 native tool set (`fs_read`, `fs_write`, `fs_edit`, `shell_exec`,
    /// `git_status`, `git_diff`).
    #[must_use]
    pub fn new(timeout_ms: u64, max_output_bytes: usize) -> Self {
        let descriptors = vec![
            NativeToolDescriptor {
                name: "fs_read".into(),
                description: "Read a UTF-8 file inside the workspace root.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "path": { "type": "string" } },
                    "required": ["path"]
                }),
                category: ActionCategory::ReadWorkspace,
                timeout_ms,
                max_output_bytes,
            },
            NativeToolDescriptor {
                name: "fs_write".into(),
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
            },
            NativeToolDescriptor {
                name: "fs_edit".into(),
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
            },
            NativeToolDescriptor {
                name: "shell_exec".into(),
                description: "Run a workspace shell command inside the platform sandbox.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": { "command": { "type": "string" } },
                    "required": ["command"]
                }),
                category: ActionCategory::BuildTestShell,
                timeout_ms,
                max_output_bytes,
            },
            NativeToolDescriptor {
                name: "git_status".into(),
                description: "Return short git working tree status for the workspace.".into(),
                parameters_schema: json!({ "type": "object", "properties": {} }),
                category: ActionCategory::ReadShell,
                timeout_ms,
                max_output_bytes,
            },
            NativeToolDescriptor {
                name: "git_diff".into(),
                description: "Return unified git diff for unstaged workspace modifications.".into(),
                parameters_schema: json!({ "type": "object", "properties": {} }),
                category: ActionCategory::ReadShell,
                timeout_ms,
                max_output_bytes,
            },
        ];
        Self {
            descriptors,
            max_output_bytes,
            timeout_ms,
        }
    }

    /// Exports provider-facing [`ToolSpec`] definitions for `CanonicalRequest::tools`.
    #[must_use]
    pub fn provider_tool_specs(&self) -> Vec<ToolSpec> {
        self.descriptors
            .iter()
            .map(|d| ToolSpec {
                name: d.name.clone(),
                description: d.description.clone(),
                input_schema: d.parameters_schema.clone(),
            })
            .collect()
    }

    /// Returns declared descriptors for inspection and tests.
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

fn cap_utf8(input: &str, max_bytes: usize) -> (String, bool) {
    if input.len() <= max_bytes {
        return (input.to_string(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    (format!("{}...[truncated]", &input[..end]), true)
}
