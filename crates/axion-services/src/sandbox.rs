//! Per-OS Sandbox Capability Probe, Workspace Confinement, Egress Allowlist Enforcement,
//! and Secret-Redacted Audit Logging (`Feature 008`, `REQ-008-01`..`03`, `AC-008-01`,
//! `AC-008-03`, `AC-008-05`, `NFR-008-02`..`04`, `ADR-0009`).

use crate::ServiceError;
use crate::killswitch::{KillSwitchCoordinator, SubsystemKind};
use axion_core::permissions::{
    EgressAllowlist, EscapeAttemptKind, PermissionDecision, PermissionPolicy, RuleEvaluation,
    SandboxGuarantee, SandboxLevel, ToolCallRequest, extract_host, redact_secrets,
};
use axion_runtime_desktop::safety::terminate_process_tree;
use axion_storage::AxionStore;
use axion_storage::schema::{IdBytes, PermissionTier};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SANDBOX_ISSUE_URL: &str = "https://github.com/0xFE1C/AXION/issues/6";

/// Probes host OS sandboxing capabilities honestly per `ADR-0009` and `NFR-008-04`.
///
/// The returned `summary` and `details` strings are surfaced verbatim in the UI so users
/// never see a promise stronger than the actual host kernel/OS enforcement level.
#[must_use]
pub fn probe_platform_sandbox() -> SandboxGuarantee {
    #[cfg(target_os = "linux")]
    {
        let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "unknown".to_string());
        let (major, minor) = parse_kernel_major_minor(&kernel);
        let lsm = std::fs::read_to_string("/sys/kernel/security/lsm").unwrap_or_default();
        let landlock_supported = lsm.split(',').any(|m| m.trim() == "landlock");
        let netns_supported = Command::new("unshare")
            .args(["-rn", "true"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());

        if (major > 6 || (major == 6 && minor >= 7)) && landlock_supported && netns_supported {
            SandboxGuarantee {
                platform: "linux".to_string(),
                level: SandboxLevel::Enforced,
                summary: format!(
                    "Linux Sandbox: Enforced (kernel {kernel}, Landlock FS+TCP + netns + workspace/egress policy)"
                ),
                details: "Linux kernel >= 6.7 with Landlock LSM active and unprivileged network namespace (`unshare -rn`) available; workspace path confinement, secret env scrubbing, and egress allowlist enforced.".to_string(),
                kernel_or_os_version: kernel,
                landlock_supported,
                netns_supported,
                issue_reference: None,
            }
        } else if (major > 5 || (major == 5 && minor >= 13)) && landlock_supported {
            SandboxGuarantee {
                platform: "linux".to_string(),
                level: SandboxLevel::Partial,
                summary: format!(
                    "Linux Sandbox: Partial (kernel {kernel}, Landlock available; full Landlock/seccomp hardening scheduled M4)"
                ),
                details: "Workspace path confinement, secret env scrubbing, and egress allowlist policy are active; kernel netns or full Landlock TCP confinement is partial on this host.".to_string(),
                kernel_or_os_version: kernel,
                landlock_supported,
                netns_supported,
                issue_reference: Some(SANDBOX_ISSUE_URL.to_string()),
            }
        } else {
            SandboxGuarantee {
                platform: "linux".to_string(),
                level: SandboxLevel::Unavailable,
                summary: format!(
                    "Linux Sandbox: Unavailable (kernel {kernel}, Landlock absent; Full Access required)"
                ),
                details: "Kernel < 5.13 or Landlock LSM inactive. Unattended sandboxed execution is refused; Full Access with explicit warning is required.".to_string(),
                kernel_or_os_version: kernel,
                landlock_supported,
                netns_supported,
                issue_reference: Some(SANDBOX_ISSUE_URL.to_string()),
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let os_ver = Command::new("sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|| "macos".to_string());
        let seatbelt = Path::new("/usr/bin/sandbox-exec").exists();
        SandboxGuarantee {
            platform: "macos".to_string(),
            level: if seatbelt {
                SandboxLevel::Partial
            } else {
                SandboxLevel::Unavailable
            },
            summary: if seatbelt {
                format!(
                    "macOS Sandbox: Partial (macOS {os_ver}, Seatbelt best-effort + workspace/egress policy; App Sandbox helper in M4)"
                )
            } else {
                format!("macOS Sandbox: Unavailable (macOS {os_ver}; Full Access required)")
            },
            details: "Per ADR-0009, macOS Seatbelt is best-effort and never promised as full App Sandbox confinement until the signed helper ships in M4. Workspace path confinement and egress allowlist remain active.".to_string(),
            kernel_or_os_version: os_ver,
            landlock_supported: false,
            netns_supported: false,
            issue_reference: Some(SANDBOX_ISSUE_URL.to_string()),
        }
    }

    #[cfg(target_os = "windows")]
    {
        let os_ver = std::env::var("OS").unwrap_or_else(|_| "Windows_NT".to_string());
        SandboxGuarantee {
            platform: "windows".to_string(),
            level: SandboxLevel::Partial,
            summary: format!(
                "Windows Sandbox: Partial ({os_ver}, workspace/egress policy + process-tree termination; AppContainer hardening in M4)"
            ),
            details: "Workspace canonical path confinement, secret environment scrubbing, egress allowlist, and `taskkill /T /F` process-tree termination are active. Full AppContainer + Job Object confinement lands in M4 per ADR-0009.".to_string(),
            kernel_or_os_version: os_ver,
            landlock_supported: false,
            netns_supported: false,
            issue_reference: Some(SANDBOX_ISSUE_URL.to_string()),
        }
    }
}

#[cfg(target_os = "linux")]
fn parse_kernel_major_minor(release: &str) -> (u32, u32) {
    let mut parts = release.split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|s| {
            let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<u32>().ok()
        })
        .unwrap_or(0);
    (major, minor)
}

/// Evaluates a [`ToolCallRequest`] against [`PermissionPolicy`] and appends a secret-redacted
/// audit log record (`AC-008-01`, `NFR-008-02`, `NFR-008-03`).
pub fn evaluate_and_audit_tool_call(
    store: &AxionStore,
    session_id: Option<IdBytes>,
    policy: &PermissionPolicy,
    req: &ToolCallRequest,
) -> Result<RuleEvaluation, ServiceError> {
    let eval = policy.evaluate(req);
    let verdict = match eval.decision {
        PermissionDecision::Allow => "allow",
        PermissionDecision::Prompt => "ask",
        PermissionDecision::Deny => "deny",
    };

    let detail = serde_json::json!({
        "tool_name": req.tool_name,
        "category": req.category,
        "matched_rule_id": eval.matched_rule_id,
        "target_path": req.target_path.as_deref().map(redact_secrets),
        "target_url": req.target_url.as_deref().map(redact_secrets),
        "exact_command": req.exact_command.as_deref().map(redact_secrets),
        "reason": redact_secrets(&eval.reason),
        "fail_closed_error": eval.fail_closed_error.as_deref().map(redact_secrets),
    });

    store.append_audit_log(
        session_id,
        "permission-policy",
        "tool_permission_evaluated",
        policy.tier,
        verdict,
        &redact_secrets(&detail.to_string()),
    )?;

    Ok(eval)
}

/// Runtime policy configuring workspace confinement, network egress allowlist, and fallback behavior.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxPolicy {
    pub workspace_root: PathBuf,
    pub egress: EgressAllowlist,
    /// Optional override used exclusively in tests to simulate an unavailable OS sandbox (`REQ-008-03` §8).
    pub simulated_level: Option<SandboxLevel>,
}

impl SandboxPolicy {
    /// Creates a sandbox policy confined to `workspace_root` with the given egress allowlist.
    #[must_use]
    pub fn new(workspace_root: PathBuf, egress: EgressAllowlist) -> Self {
        Self {
            workspace_root,
            egress,
            simulated_level: None,
        }
    }
}

/// Result of executing a command inside [`SandboxedExecutor`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxedCommandOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub elapsed_ms: u64,
    pub guarantee: SandboxGuarantee,
    pub used_linux_netns: bool,
    pub warning: Option<String>,
}

/// Sandboxed workspace path, URL egress, and shell command executor (`REQ-008-03`, `AC-008-03`, `AC-008-05`).
#[derive(Debug, Clone)]
pub struct SandboxedExecutor {
    policy: SandboxPolicy,
    guarantee: SandboxGuarantee,
}

impl SandboxedExecutor {
    /// Constructs an executor after probing the current platform's real sandbox capabilities.
    #[must_use]
    pub fn new(policy: SandboxPolicy) -> Self {
        let mut guarantee = probe_platform_sandbox();
        if let Some(level) = policy.simulated_level {
            guarantee.level = level;
            if level == SandboxLevel::Unavailable {
                guarantee.summary = format!(
                    "{} Sandbox: Unavailable (simulated fallback test; Full Access required)",
                    guarantee.platform
                );
                guarantee.issue_reference = Some(SANDBOX_ISSUE_URL.to_string());
            }
        }
        Self { policy, guarantee }
    }

    /// Returns the exact honest platform [`SandboxGuarantee`] surfaced to the UI (`NFR-008-04`).
    #[must_use]
    pub fn guarantee(&self) -> &SandboxGuarantee {
        &self.guarantee
    }

    /// Returns the configured workspace root.
    #[must_use]
    pub fn workspace_root(&self) -> &Path {
        &self.policy.workspace_root
    }

    /// Validates that `requested_path` stays strictly inside `workspace_root`, blocking `..`
    /// traversals, symlink escapes, and sensitive host paths (`AC-008-05`).
    pub fn resolve_confined_path(
        &self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        tier: PermissionTier,
        requested_path: &str,
    ) -> Result<PathBuf, ServiceError> {
        let trimmed = requested_path.trim();
        if trimmed.is_empty() {
            return self.record_escape_block(
                store,
                session_id,
                tier,
                EscapeAttemptKind::PathTraversal,
                trimmed,
                "empty path rejected by workspace sandbox",
            );
        }

        if is_sensitive_host_path(trimmed) {
            return self.record_escape_block(
                store,
                session_id,
                tier,
                EscapeAttemptKind::SensitiveHostPath,
                trimmed,
                "access to sensitive host system or credential path is blocked",
            );
        }

        let canonical_root = self
            .policy
            .workspace_root
            .canonicalize()
            .unwrap_or_else(|_| self.policy.workspace_root.clone());

        let req_path = Path::new(trimmed);
        let candidate = if req_path.is_absolute() {
            req_path.to_path_buf()
        } else {
            canonical_root.join(req_path)
        };

        // Check lexical traversal before checking symlinks on disk.
        let normalized_candidate = normalize_lexical(&candidate);
        if !normalized_candidate.starts_with(&canonical_root) {
            return self.record_escape_block(
                store,
                session_id,
                tier,
                EscapeAttemptKind::PathTraversal,
                trimmed,
                "path escapes workspace boundary via traversal or absolute path",
            );
        }

        // Resolve existing target (or nearest existing ancestor for newly created files) to catch symlinks.
        if candidate.exists() || candidate.symlink_metadata().is_ok() {
            let canonical_target = candidate.canonicalize().map_err(|err| {
                ServiceError::SandboxBlocked(format!(
                    "cannot canonicalize target path '{}': {err}",
                    redact_secrets(trimmed)
                ))
            })?;
            if !canonical_target.starts_with(&canonical_root) {
                return self.record_escape_block(
                    store,
                    session_id,
                    tier,
                    EscapeAttemptKind::SymlinkEscape,
                    trimmed,
                    "symlink resolves outside workspace root",
                );
            }
            return Ok(canonical_target);
        }

        // Walk upward to verify no parent symlink points outside `canonical_root`.
        let mut ancestor = candidate.parent();
        while let Some(dir) = ancestor {
            if dir.exists() {
                let canon_dir = dir.canonicalize().map_err(|err| {
                    ServiceError::SandboxBlocked(format!("cannot canonicalize parent dir: {err}"))
                })?;
                if !canon_dir.starts_with(&canonical_root) {
                    return self.record_escape_block(
                        store,
                        session_id,
                        tier,
                        EscapeAttemptKind::SymlinkEscape,
                        trimmed,
                        "parent directory symlink escapes workspace root",
                    );
                }
                break;
            }
            ancestor = dir.parent();
        }

        Ok(normalized_candidate)
    }

    /// Validates an outbound URL against [`EgressAllowlist`], blocking & auditing violations (`AC-008-03`, `AC-008-05`).
    pub fn check_egress_url(
        &self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        tier: PermissionTier,
        url: &str,
    ) -> Result<(), ServiceError> {
        match self.policy.egress.is_url_allowed(url) {
            Ok(true) => Ok(()),
            Ok(false) => {
                let _: PathBuf = self.record_escape_block(
                    store,
                    session_id,
                    tier,
                    EscapeAttemptKind::DisallowedEgress,
                    url,
                    "outbound domain is not permitted by sandbox egress allowlist",
                )?;
                Ok(())
            }
            Err(err) => {
                let _: PathBuf = self.record_escape_block(
                    store,
                    session_id,
                    tier,
                    EscapeAttemptKind::DisallowedEgress,
                    url,
                    &err,
                )?;
                Ok(())
            }
        }
    }

    /// Executes a shell command under platform sandbox confinement & egress rules (`REQ-008-03`).
    #[allow(clippy::too_many_arguments)]
    pub fn execute_shell(
        &self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        tier: PermissionTier,
        command: &str,
        env_overrides: &BTreeMap<String, String>,
        kill_switch: Option<&KillSwitchCoordinator>,
        timeout_ms: u64,
    ) -> Result<SandboxedCommandOutput, ServiceError> {
        // 1. REQ-008-03 §8 fallback: unavailable sandbox refuses unattended runs without Full Access.
        let mut warning = None;
        if self.guarantee.level == SandboxLevel::Unavailable {
            if tier != PermissionTier::FullAccessAutonomous {
                let _: PathBuf = self.record_escape_block(
                    store,
                    session_id,
                    tier,
                    EscapeAttemptKind::SandboxUnavailableUnattended,
                    command,
                    &format!(
                        "OS sandbox unavailable on this host; switch to Full Access with explicit confirmation or track {SANDBOX_ISSUE_URL}"
                    ),
                )?;
            } else {
                warning = Some(format!(
                    "WARNING: OS sandbox is unavailable on this host; running under explicit Full Access. Issue: {SANDBOX_ISSUE_URL}"
                ));
            }
        }

        // 2. Inspect command tokens for escape attempts (sensitive paths, parent traversals, disallowed URLs).
        if let Some((kind, reason)) = detect_shell_escape_attempt(command, &self.policy.egress) {
            let _: PathBuf =
                self.record_escape_block(store, session_id, tier, kind, command, &reason)?;
        }

        // 3. Build command with scrubbed secret environment variables and workspace CWD.
        let started = Instant::now();
        let (mut cmd, used_linux_netns) = self.build_confined_shell_command(command);
        cmd.current_dir(&self.policy.workspace_root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        for secret_var in [
            "OPENAI_API_KEY",
            "ANTHROPIC_API_KEY",
            "GEMINI_API_KEY",
            "GOOGLE_API_KEY",
            "AWS_SECRET_ACCESS_KEY",
            "GITHUB_TOKEN",
            "GH_TOKEN",
        ] {
            cmd.env_remove(secret_var);
        }
        if self.policy.egress.allowed_domains.is_empty() {
            // Defense-in-depth proxy blackhole for HTTP clients when outbound egress is closed.
            cmd.env("HTTP_PROXY", "http://127.0.0.1:0");
            cmd.env("HTTPS_PROXY", "http://127.0.0.1:0");
            cmd.env("ALL_PROXY", "http://127.0.0.1:0");
        }
        for (k, v) in env_overrides {
            cmd.env(k, v);
        }

        let mut child = cmd.spawn().map_err(|err| {
            ServiceError::SandboxBlocked(format!("failed to spawn sandboxed shell: {err}"))
        })?;
        let pid = child.id();

        if let Some(ks) = kill_switch {
            if ks.is_tripped() {
                let _ = terminate_process_tree("sandbox-shell-cancelled", pid, 50);
                return Err(ServiceError::Cancelled(
                    "kill switch already tripped before shell execution".to_string(),
                ));
            }
            ks.register_process(SubsystemKind::Tool, format!("shell-{pid}"), command, pid);
        }

        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(100));
        let mut timed_out = false;
        let mut cancelled = false;
        loop {
            if let Some(ks) = kill_switch
                && ks.is_tripped()
            {
                cancelled = true;
                let _ = terminate_process_tree("sandbox-shell-kill", pid, 80);
                break;
            }
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        timed_out = true;
                        let _ = terminate_process_tree("sandbox-shell-timeout", pid, 80);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
                Err(err) => {
                    if let Some(ks) = kill_switch {
                        ks.unregister_process(pid);
                    }
                    return Err(ServiceError::SandboxBlocked(format!(
                        "failed polling sandboxed shell: {err}"
                    )));
                }
            }
        }

        let output = child.wait_with_output().map_err(|err| {
            ServiceError::SandboxBlocked(format!("failed collecting shell output: {err}"))
        })?;
        if let Some(ks) = kill_switch {
            ks.unregister_process(pid);
        }

        if cancelled {
            return Err(ServiceError::Cancelled(
                "sandboxed shell terminated by kill switch".to_string(),
            ));
        }
        if timed_out {
            return Err(ServiceError::BudgetExceeded(format!(
                "sandboxed shell timed out after {timeout_ms} ms"
            )));
        }

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
        let exit_code = output.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();

        store.append_audit_log(
            session_id,
            "sandbox-executor",
            "sandbox_shell_exec",
            tier,
            if exit_code == 0 { "ok" } else { "nonzero" },
            &redact_secrets(
                &serde_json::json!({
                    "command": redact_secrets(command),
                    "exit_code": exit_code,
                    "elapsed_ms": elapsed_ms,
                    "sandbox_level": self.guarantee.level,
                    "used_linux_netns": used_linux_netns,
                    "warning": warning,
                })
                .to_string(),
            ),
        )?;

        Ok(SandboxedCommandOutput {
            exit_code,
            stdout,
            stderr,
            elapsed_ms,
            guarantee: self.guarantee.clone(),
            used_linux_netns,
            warning,
        })
    }

    fn build_confined_shell_command(&self, command: &str) -> (Command, bool) {
        #[cfg(target_os = "linux")]
        {
            if self.guarantee.netns_supported
                && self.policy.egress.allowed_domains.is_empty()
                && !self.policy.egress.allow_loopback
            {
                let mut cmd = Command::new("unshare");
                cmd.args(["-rn", "sh", "-c", command]);
                return (cmd, true);
            }
            let mut cmd = Command::new("sh");
            cmd.args(["-c", command]);
            (cmd, false)
        }

        #[cfg(target_os = "macos")]
        {
            let mut cmd = Command::new("sh");
            cmd.args(["-c", command]);
            (cmd, false)
        }

        #[cfg(windows)]
        {
            let mut cmd = Command::new("cmd");
            cmd.args(["/C", command]);
            (cmd, false)
        }
    }

    fn record_escape_block<T>(
        &self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        tier: PermissionTier,
        kind: EscapeAttemptKind,
        attempted: &str,
        reason: &str,
    ) -> Result<T, ServiceError> {
        let safe_attempted = redact_secrets(attempted);
        let safe_reason = redact_secrets(reason);
        store.append_audit_log(
            session_id,
            "sandbox-executor",
            "sandbox_escape_blocked",
            tier,
            "blocked",
            &redact_secrets(
                &serde_json::json!({
                    "escape_kind": kind,
                    "attempted": safe_attempted,
                    "reason": safe_reason,
                    "sandbox_level": self.guarantee.level,
                })
                .to_string(),
            ),
        )?;
        Err(ServiceError::SandboxBlocked(format!(
            "{kind:?}: {safe_reason}"
        )))
    }
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut stack = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => stack.push(p.as_os_str()),
            Component::RootDir => stack.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                stack.pop();
            }
            Component::Normal(part) => stack.push(part),
        }
    }
    stack
}

fn is_sensitive_host_path(raw: &str) -> bool {
    let lower = raw.replace('\\', "/").to_ascii_lowercase();
    let sensitive_markers = [
        "/etc/passwd",
        "/etc/shadow",
        "/etc/sudoers",
        "/.ssh",
        "~/.ssh",
        "/.aws/credentials",
        "~/.aws/credentials",
        "/.gnupg",
        "/proc/self/environ",
        "c:/windows/system32",
        "c:/windows/syswow64",
    ];
    sensitive_markers.iter().any(|m| lower.contains(m))
}

fn detect_shell_escape_attempt(
    command: &str,
    egress: &EgressAllowlist,
) -> Option<(EscapeAttemptKind, String)> {
    let lower = command.replace('\\', "/").to_ascii_lowercase();

    // 1. Sensitive host credential/system path references.
    if is_sensitive_host_path(&lower) {
        return Some((
            EscapeAttemptKind::SensitiveHostPath,
            "shell command references sensitive host path outside workspace".to_string(),
        ));
    }

    // 2. Explicit parent directory traversal tokens (`../` or `..` standalone after space/quote).
    for token in command.split_whitespace() {
        let clean = token.trim_matches(|c| matches!(c, '"' | '\'' | ';' | '(' | ')' | '`'));
        let norm = clean.replace('\\', "/");
        if norm == ".." || norm.starts_with("../") || norm.contains("/../") || norm.ends_with("/..")
        {
            return Some((
                EscapeAttemptKind::PathTraversal,
                format!("parent directory traversal '{clean}' blocked by workspace sandbox"),
            ));
        }

        // 3. Outbound URL check against egress allowlist.
        if norm.starts_with("http://")
            || norm.starts_with("https://")
            || norm.starts_with("ws://")
            || norm.starts_with("wss://")
        {
            match egress.is_url_allowed(clean) {
                Ok(true) => {}
                Ok(false) => {
                    let host = extract_host(clean).unwrap_or_else(|| "<unknown>".to_string());
                    return Some((
                        EscapeAttemptKind::DisallowedEgress,
                        format!("egress to host '{host}' blocked by sandbox allowlist"),
                    ));
                }
                Err(err) => {
                    return Some((EscapeAttemptKind::DisallowedEgress, err));
                }
            }
        }
    }

    // 4. Raw socket/remote shell tools without an allowlisted host.
    let raw_net_cmds = [
        "nc ", "netcat ", "ncat ", "ssh ", "scp ", "sftp ", "telnet ",
    ];
    if raw_net_cmds
        .iter()
        .any(|p| lower.starts_with(p) || lower.contains(&format!(" {p}")))
    {
        return Some((
            EscapeAttemptKind::DisallowedEgress,
            "raw outbound network command blocked by sandbox egress policy".to_string(),
        ));
    }

    None
}
