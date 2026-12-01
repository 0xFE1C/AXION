//! Extensibility Engine: `SKILL.md` Loader, `axion-plugin.toml` Manifests, Slash Commands,
//! and Deterministic Lifecycle Hooks (`T019`, `INV-011`).

use crate::ServiceError;
use axion_storage::schema::{ExtensionKind, ExtensionRecord, IdBytes, PermissionTier};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Parsed `SKILL.md` frontmatter descriptor (`api.yaml` Section C).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillDescriptor {
    pub name: String,
    pub description: String,
    pub version: String,
    pub source_path: String,
    pub body_markdown: String,
}

/// Parsed `axion-plugin.toml` manifest descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub permissions: Vec<String>,
    pub commands: Vec<String>,
    pub hooks: Vec<String>,
}

/// All 7 canonical AXION lifecycle hook events (`api.yaml` Section C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HookEvent {
    PreToolUse,
    PostToolUse,
    PreCompaction,
    PostCompaction,
    PreMerge,
    OnApprovalRequired,
    OnKillSwitch,
}

/// Structured decision returned by a Lifecycle Hook on stdout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HookResponse {
    pub decision: String, // "allow" | "deny" | "modify"
    pub reason: Option<String>,
    pub modified_payload: Option<Value>,
}

/// Indexes `SKILL.md` bundles and `axion-plugin.toml` manifests into `TABLE_SKILLS_AND_PROCEDURES`.
pub struct ExtensionRegistry;

impl ExtensionRegistry {
    /// Parses a `SKILL.md` file with `---` YAML frontmatter (`name` and `description` required).
    pub fn parse_skill_md(path: &Path) -> Result<SkillDescriptor, ServiceError> {
        let raw = fs::read_to_string(path)
            .map_err(|err| ServiceError::HookDenied(format!("read {}: {err}", path.display())))?;
        let trimmed = raw.trim_start();
        let Some(rest) = trimmed.strip_prefix("---") else {
            return Err(ServiceError::HookDenied(format!(
                "{} missing YAML frontmatter",
                path.display()
            )));
        };
        let Some(end_idx) = rest.find("\n---") else {
            return Err(ServiceError::HookDenied(format!(
                "{} unterminated frontmatter",
                path.display()
            )));
        };
        let header = &rest[..end_idx];
        let body = rest[end_idx + 4..].trim().to_string();

        let mut name = String::new();
        let mut description = String::new();
        let mut version = String::from("1.0.0");

        for line in header.lines() {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim().trim_matches('"').trim_matches('\'');
                match key {
                    "name" => name = val.to_string(),
                    "description" => description = val.to_string(),
                    "version" => version = val.to_string(),
                    _ => {}
                }
            }
        }

        if name.is_empty() || description.is_empty() {
            return Err(ServiceError::HookDenied(format!(
                "{} missing required frontmatter fields (name, description)",
                path.display()
            )));
        }

        Ok(SkillDescriptor {
            name,
            description,
            version,
            source_path: path.display().to_string(),
            body_markdown: body,
        })
    }

    /// Parses a minimal `axion-plugin.toml` manifest cleanly.
    pub fn parse_plugin_toml(path: &Path) -> Result<PluginManifest, ServiceError> {
        let raw = fs::read_to_string(path)
            .map_err(|err| ServiceError::HookDenied(format!("read {}: {err}", path.display())))?;
        let mut id = String::new();
        let mut name = String::new();
        let mut version = String::from("0.1.0");
        let mut permissions = Vec::new();
        let mut commands = Vec::new();
        let mut hooks = Vec::new();

        for line in raw.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = l.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "id" => id = unquote(val),
                    "name" => name = unquote(val),
                    "version" => version = unquote(val),
                    "permissions" => permissions = parse_toml_string_array(val),
                    "commands" => commands = parse_toml_string_array(val),
                    "hooks" => hooks = parse_toml_string_array(val),
                    _ => {}
                }
            }
        }

        if id.is_empty() || name.is_empty() {
            return Err(ServiceError::HookDenied(format!(
                "{} missing required plugin id or name",
                path.display()
            )));
        }

        Ok(PluginManifest {
            id,
            name,
            version,
            permissions,
            commands,
            hooks,
        })
    }

    /// Scans `root_dir` recursively for `SKILL.md` and `axion-plugin.toml`, persisting them to `redb`.
    pub fn index_extensions_dir(
        store: &AxionStore,
        root_dir: &Path,
    ) -> Result<usize, ServiceError> {
        if !root_dir.exists() {
            return Ok(0);
        }
        let mut count = 0usize;
        let mut stack = vec![root_dir.to_path_buf()];

        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if fname == "SKILL.md" {
                    let skill = Self::parse_skill_md(&path)?;
                    store.upsert_extension(&ExtensionRecord {
                        canonical_id: skill.name.clone(),
                        kind: ExtensionKind::Skill,
                        name: skill.name.clone(),
                        version: skill.version.clone(),
                        enabled: true,
                        source_path: skill.source_path.clone(),
                        config_json: serde_json::to_string(&skill).unwrap_or_default(),
                        updated_at_ms: now_ms(),
                    })?;
                    count += 1;
                } else if fname == "axion-plugin.toml" {
                    let plugin = Self::parse_plugin_toml(&path)?;
                    let now = now_ms();
                    store.upsert_extension(&ExtensionRecord {
                        canonical_id: plugin.id.clone(),
                        kind: ExtensionKind::Plugin,
                        name: plugin.name.clone(),
                        version: plugin.version.clone(),
                        enabled: true,
                        source_path: path.display().to_string(),
                        config_json: serde_json::to_string(&plugin).unwrap_or_default(),
                        updated_at_ms: now,
                    })?;
                    count += 1;

                    for cmd in &plugin.commands {
                        store.upsert_extension(&ExtensionRecord {
                            canonical_id: format!("{}:{cmd}", plugin.id),
                            kind: ExtensionKind::SlashCommand,
                            name: cmd.clone(),
                            version: plugin.version.clone(),
                            enabled: true,
                            source_path: path.display().to_string(),
                            config_json: json!({"plugin_id": plugin.id, "command": cmd})
                                .to_string(),
                            updated_at_ms: now,
                        })?;
                    }
                    for hook in &plugin.hooks {
                        store.upsert_extension(&ExtensionRecord {
                            canonical_id: format!("{}:{hook}", plugin.id),
                            kind: ExtensionKind::LifecycleHook,
                            name: hook.clone(),
                            version: plugin.version.clone(),
                            enabled: true,
                            source_path: path.display().to_string(),
                            config_json: json!({"plugin_id": plugin.id, "command": hook})
                                .to_string(),
                            updated_at_ms: now,
                        })?;
                    }
                }
            }
        }

        Ok(count)
    }
}

/// Deterministic Lifecycle Hook executor enforcing `INV-011` (`AXION_ERR_HOOK_DENIED`).
pub struct LifecycleHookRunner;

impl LifecycleHookRunner {
    /// Runs an external lifecycle hook command with stdin JSON and bounded timeout.
    ///
    /// Returning `decision: "deny"` or timing out fails closed with `AXION_ERR_HOOK_DENIED`
    /// and writes an immutable entry to `TABLE_AUDIT_LOG`.
    #[allow(clippy::too_many_arguments)]
    pub async fn run_hook(
        store: &AxionStore,
        session_id: Option<IdBytes>,
        event: HookEvent,
        hook_shell_cmd: &str,
        workspace_path: &str,
        payload: Value,
        permission_tier: PermissionTier,
        timeout_ms: u64,
    ) -> Result<HookResponse, ServiceError> {
        let stdin_payload = json!({
            "event": format!("{event:?}"),
            "workspace_path": workspace_path,
            "payload": payload,
        })
        .to_string();

        let mut child = spawn_shell_hook(hook_shell_cmd)?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(stdin_payload.as_bytes()).await;
            let _ = stdin.shutdown().await;
        }

        let output = match tokio::time::timeout(
            Duration::from_millis(timeout_ms.max(100)),
            child.wait_with_output(),
        )
        .await
        {
            Ok(Ok(out)) => out,
            Ok(Err(err)) => {
                let msg = format!("hook execution failed: {err}");
                let _ = store.append_audit_log(
                    session_id,
                    "lifecycle-hook",
                    &format!("{event:?}"),
                    permission_tier,
                    "deny",
                    &json!({"reason": msg}).to_string(),
                );
                return Err(ServiceError::HookDenied(msg));
            }
            Err(_) => {
                let msg = format!("hook timed out after {timeout_ms}ms (fail-closed)");
                let _ = store.append_audit_log(
                    session_id,
                    "lifecycle-hook",
                    &format!("{event:?}"),
                    permission_tier,
                    "deny_timeout",
                    &json!({"reason": msg}).to_string(),
                );
                return Err(ServiceError::HookDenied(msg));
            }
        };

        let stdout_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let parsed: HookResponse = serde_json::from_str(&stdout_str).map_err(|err| {
            let msg = format!("invalid hook JSON response: {err}");
            let _ = store.append_audit_log(
                session_id,
                "lifecycle-hook",
                &format!("{event:?}"),
                permission_tier,
                "deny_invalid",
                &json!({"reason": msg}).to_string(),
            );
            ServiceError::HookDenied(msg)
        })?;

        if parsed.decision == "deny" {
            let reason = parsed
                .reason
                .clone()
                .unwrap_or_else(|| "denied by lifecycle hook".to_string());
            let _ = store.append_audit_log(
                session_id,
                "lifecycle-hook",
                &format!("{event:?}"),
                permission_tier,
                "deny",
                &json!({"reason": reason}).to_string(),
            );
            return Err(ServiceError::HookDenied(reason));
        }

        let _ = store.append_audit_log(
            session_id,
            "lifecycle-hook",
            &format!("{event:?}"),
            permission_tier,
            &parsed.decision,
            &json!({"reason": parsed.reason}).to_string(),
        );
        Ok(parsed)
    }
}

#[cfg(unix)]
fn spawn_shell_hook(cmd: &str) -> Result<tokio::process::Child, ServiceError> {
    Command::new("sh")
        .args(["-c", cmd])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| ServiceError::HookDenied(err.to_string()))
}

#[cfg(windows)]
fn spawn_shell_hook(cmd: &str) -> Result<tokio::process::Child, ServiceError> {
    Command::new("cmd")
        .args(["/C", cmd])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| ServiceError::HookDenied(err.to_string()))
}

fn unquote(val: &str) -> String {
    val.trim().trim_matches('"').trim_matches('\'').to_string()
}

fn parse_toml_string_array(val: &str) -> Vec<String> {
    val.trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(unquote)
        .filter(|s| !s.is_empty())
        .collect()
}
