//! Core-side `PermissionTier` matrix, scoped allow/ask/deny rules, exact approval prompt
//! formatting, secret redaction, and platform sandbox domain contracts
//! (`Feature 008`, `REQ-008-01`..`04`, `AC-008-01`..`06`, `ADR-0009`).
//!
//! UI permission toggles are advisory only; every tool and runtime RPC MUST pass
//! [`PermissionPolicy::evaluate`] or [`evaluate_permission`] inside `axion-core`
//! before any external side effect occurs.

use crate::PermissionTier;
use serde::{Deserialize, Serialize};

/// Tool / runtime action categories enforced at the core boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionCategory {
    ReadWorkspace,
    WriteWorkspace,
    ReadShell,
    BuildTestShell,
    DestructiveShell,
    BrowserInspect,
    BrowserMutate,
    MobileRuntime,
    DesktopInspect,
    DesktopInput,
    OfficeGenerate,
    ExternalMcpWrite,
}

/// Deterministic decision returned by [`evaluate_permission`] and [`PermissionPolicy::evaluate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    /// Proceed directly (after creating required Savepoint / Checkpoint).
    Allow,
    /// Suspend execution in `AwaitingApproval` and display an exact [`ApprovalPrompt`].
    Prompt,
    /// Hard-block with `AXION_ERR_PERMISSION_DENIED`.
    Deny,
}

/// Explicit per-rule verdict configured by user or workspace policy (`REQ-008-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleDecision {
    Allow,
    Ask,
    Deny,
}

/// Scope selector attached to a [`PermissionRule`] (`REQ-008-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "pattern", rename_all = "snake_case")]
pub enum RuleScope {
    /// Applies to all invocations of the rule's tool.
    Any,
    /// Matches normalized workspace file paths using glob wildcards (`*`, `**`, `?`).
    PathGlob(String),
    /// Matches hostnames / domains (`example.com` or `*.example.com`).
    Domain(String),
    /// Matches shell or tool command lines using glob wildcards (`*`, `?`).
    CommandPattern(String),
}

/// Scoped permission rule evaluated before tier defaults (`REQ-008-01`, `REQ-008-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRule {
    pub rule_id: String,
    /// Tool name or `"*"` wildcard matching any tool.
    pub tool_name: String,
    pub decision: RuleDecision,
    pub scope: RuleScope,
    /// `true` when created from an approval dialog's scoped "Always allow" button.
    pub always_allow: bool,
    pub reason: String,
}

/// Concrete tool-call invocation presented to [`PermissionPolicy::evaluate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallRequest {
    pub tool_name: String,
    pub category: ActionCategory,
    pub target_path: Option<String>,
    pub target_url: Option<String>,
    pub exact_command: Option<String>,
    pub unified_diff: Option<String>,
    /// Populated when a diff cannot be rendered (e.g. binary file), triggering `REQ-008-02` §8 fallback.
    pub diff_render_error: Option<String>,
}

/// Result of evaluating a [`ToolCallRequest`] against [`PermissionPolicy`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEvaluation {
    pub decision: PermissionDecision,
    pub matched_rule_id: Option<String>,
    pub reason: String,
    /// Non-`None` when a rule could not be evaluated and policy failed closed (`REQ-008-01` §8).
    pub fail_closed_error: Option<String>,
}

/// Exact HITL approval dialog payload shown to the user (`REQ-008-02`, `AC-008-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalPrompt {
    pub approval_id: String,
    pub tool_name: String,
    pub title: String,
    pub risk_summary: String,
    pub exact_command: Option<String>,
    pub unified_diff: Option<String>,
    pub target_url: Option<String>,
    pub target_path: Option<String>,
    /// Explicit raw command + file path fallback shown when a diff cannot be rendered (`REQ-008-02` §8).
    pub raw_fallback_notice: Option<String>,
    pub requires_explicit_confirmation: bool,
    pub suggested_always_allow_scope: RuleScope,
}

impl ApprovalPrompt {
    /// Builds an exact approval dialog payload from a tool request and policy evaluation.
    #[must_use]
    pub fn from_request(
        approval_id: impl Into<String>,
        req: &ToolCallRequest,
        eval: &RuleEvaluation,
    ) -> Self {
        let mut requires_explicit_confirmation = eval.fail_closed_error.is_some();
        let raw_fallback_notice = if let Some(ref err) = req.diff_render_error {
            requires_explicit_confirmation = true;
            let raw_cmd = req.exact_command.as_deref().unwrap_or("<no shell command>");
            let raw_path = req.target_path.as_deref().unwrap_or("<no file path>");
            Some(format!(
                "Diff unavailable ({err}). Explicit confirmation required for path '{raw_path}' and command '{raw_cmd}'."
            ))
        } else if req.category == ActionCategory::WriteWorkspace && req.unified_diff.is_none() {
            requires_explicit_confirmation = true;
            let raw_cmd = req
                .exact_command
                .as_deref()
                .unwrap_or(req.tool_name.as_str());
            let raw_path = req.target_path.as_deref().unwrap_or("<unspecified path>");
            Some(format!(
                "Diff could not be rendered. Explicit confirmation required for raw command '{raw_cmd}' on '{raw_path}'."
            ))
        } else {
            None
        };

        let suggested_always_allow_scope = if let Some(ref url) = req.target_url {
            extract_host(url).map_or(RuleScope::Any, RuleScope::Domain)
        } else if let Some(ref path) = req.target_path {
            RuleScope::PathGlob(normalize_path_slashes(path))
        } else if let Some(ref cmd) = req.exact_command {
            RuleScope::CommandPattern(cmd.clone())
        } else {
            RuleScope::Any
        };

        let title = format!("Approve {}", req.tool_name);
        let risk_summary = eval.reason.clone();

        Self {
            approval_id: approval_id.into(),
            tool_name: req.tool_name.clone(),
            title,
            risk_summary,
            exact_command: req.exact_command.clone(),
            unified_diff: req.unified_diff.clone(),
            target_url: req.target_url.clone(),
            target_path: req.target_path.clone(),
            raw_fallback_notice,
            requires_explicit_confirmation,
            suggested_always_allow_scope,
        }
    }
}

/// Evaluates an [`ActionCategory`] against the active [`PermissionTier`] per `domain-types.md`.
#[must_use]
pub const fn evaluate_permission(
    tier: PermissionTier,
    action: ActionCategory,
) -> PermissionDecision {
    use ActionCategory as A;
    use PermissionDecision as D;
    use PermissionTier as T;

    match (tier, action) {
        // Always allowed across every tier (read-only observation).
        (_, A::ReadWorkspace | A::ReadShell | A::BrowserInspect | A::DesktopInspect) => D::Allow,

        // ReadOnly tier.
        (T::ReadOnly, A::BuildTestShell | A::OfficeGenerate) => D::Prompt,
        (T::ReadOnly, _) => D::Deny,

        // WorkspaceWrite tier.
        (T::WorkspaceWrite, A::WriteWorkspace | A::BuildTestShell | A::OfficeGenerate) => D::Allow,
        (
            T::WorkspaceWrite,
            A::DestructiveShell
            | A::BrowserMutate
            | A::MobileRuntime
            | A::DesktopInput
            | A::ExternalMcpWrite,
        ) => D::Prompt,

        // ScopedRuntime tier.
        (
            T::ScopedRuntime,
            A::WriteWorkspace
            | A::BuildTestShell
            | A::BrowserMutate
            | A::MobileRuntime
            | A::DesktopInput
            | A::OfficeGenerate,
        ) => D::Allow,
        (T::ScopedRuntime, A::DestructiveShell | A::ExternalMcpWrite) => D::Prompt,

        // FullAccessAutonomous tier (destructive shell still prompts unless explicitly allowlisted).
        (T::FullAccessAutonomous, A::DestructiveShell) => D::Prompt,
        (T::FullAccessAutonomous, _) => D::Allow,
    }
}

/// Ordered policy combining base [`PermissionTier`] with scoped allow/ask/deny rules (`REQ-008-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionPolicy {
    pub tier: PermissionTier,
    rules: Vec<PermissionRule>,
    next_rule_seq: u64,
}

impl Default for PermissionPolicy {
    fn default() -> Self {
        Self::new(PermissionTier::WorkspaceWrite)
    }
}

impl PermissionPolicy {
    /// Creates a policy backed by `tier` with no custom rules.
    #[must_use]
    pub const fn new(tier: PermissionTier) -> Self {
        Self {
            tier,
            rules: Vec::new(),
            next_rule_seq: 1,
        }
    }

    /// Appends an explicit scoped rule.
    pub fn add_rule(&mut self, rule: PermissionRule) {
        self.rules.push(rule);
    }

    /// Grants a scoped, revocable "Always allow" rule (`REQ-008-02`).
    pub fn grant_always_allow(
        &mut self,
        tool_name: impl Into<String>,
        scope: RuleScope,
        reason: impl Into<String>,
    ) -> PermissionRule {
        let rule_id = format!("always-allow-{}", self.next_rule_seq);
        self.next_rule_seq = self.next_rule_seq.saturating_add(1);
        let rule = PermissionRule {
            rule_id,
            tool_name: tool_name.into(),
            decision: RuleDecision::Allow,
            scope,
            always_allow: true,
            reason: reason.into(),
        };
        self.rules.push(rule.clone());
        rule
    }

    /// Revokes a previously installed rule by `rule_id`; returns `true` if a rule was removed.
    pub fn revoke_rule(&mut self, rule_id: &str) -> bool {
        let before = self.rules.len();
        self.rules.retain(|r| r.rule_id != rule_id);
        self.rules.len() != before
    }

    /// Returns all currently active scoped rules.
    #[must_use]
    pub fn rules(&self) -> &[PermissionRule] {
        &self.rules
    }

    /// Evaluates `req` with strict precedence (`Deny` > `Allow` > `Ask` > base tier).
    ///
    /// Per `REQ-008-01` §8: if any applicable rule cannot be evaluated (e.g. invalid glob or
    /// empty scope pattern), evaluation fails closed (`Deny`) with `fail_closed_error` populated
    /// so the caller can prompt the user explicitly.
    #[must_use]
    pub fn evaluate(&self, req: &ToolCallRequest) -> RuleEvaluation {
        let mut matched_allow: Option<&PermissionRule> = None;
        let mut matched_ask: Option<&PermissionRule> = None;

        for rule in &self.rules {
            if rule.tool_name != "*" && rule.tool_name != req.tool_name {
                continue;
            }
            match scope_matches(&rule.scope, req) {
                Err(err) => {
                    return RuleEvaluation {
                        decision: PermissionDecision::Deny,
                        matched_rule_id: Some(rule.rule_id.clone()),
                        reason: format!(
                            "Rule '{}' could not be evaluated ({err}); failing closed and requiring user confirmation.",
                            rule.rule_id
                        ),
                        fail_closed_error: Some(err),
                    };
                }
                Ok(false) => continue,
                Ok(true) => match rule.decision {
                    RuleDecision::Deny => {
                        return RuleEvaluation {
                            decision: PermissionDecision::Deny,
                            matched_rule_id: Some(rule.rule_id.clone()),
                            reason: if rule.reason.is_empty() {
                                format!("Denied by scoped rule '{}'", rule.rule_id)
                            } else {
                                rule.reason.clone()
                            },
                            fail_closed_error: None,
                        };
                    }
                    RuleDecision::Allow => {
                        if matched_allow.is_none() {
                            matched_allow = Some(rule);
                        }
                    }
                    RuleDecision::Ask => {
                        if matched_ask.is_none() {
                            matched_ask = Some(rule);
                        }
                    }
                },
            }
        }

        if let Some(rule) = matched_allow {
            return RuleEvaluation {
                decision: PermissionDecision::Allow,
                matched_rule_id: Some(rule.rule_id.clone()),
                reason: if rule.reason.is_empty() {
                    format!("Allowed by scoped rule '{}'", rule.rule_id)
                } else {
                    rule.reason.clone()
                },
                fail_closed_error: None,
            };
        }

        if let Some(rule) = matched_ask {
            return RuleEvaluation {
                decision: PermissionDecision::Prompt,
                matched_rule_id: Some(rule.rule_id.clone()),
                reason: if rule.reason.is_empty() {
                    format!("Approval requested by scoped rule '{}'", rule.rule_id)
                } else {
                    rule.reason.clone()
                },
                fail_closed_error: None,
            };
        }

        let decision = evaluate_permission(self.tier, req.category);
        let reason = match decision {
            PermissionDecision::Allow => format!(
                "Allowed by base {:?} tier for {:?}",
                self.tier, req.category
            ),
            PermissionDecision::Prompt => format!(
                "Approval required under {:?} tier for {:?}",
                self.tier, req.category
            ),
            PermissionDecision::Deny => {
                format!("Denied by base {:?} tier for {:?}", self.tier, req.category)
            }
        };

        RuleEvaluation {
            decision,
            matched_rule_id: None,
            reason,
            fail_closed_error: None,
        }
    }
}

/// Platform sandbox confinement level reported by the capability probe (`ADR-0009`, `NFR-008-04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SandboxLevel {
    /// Kernel-enforced filesystem and/or network namespace isolation active.
    Enforced,
    /// Partial platform confinement (e.g. policy + process-tree or best-effort Seatbelt).
    Partial,
    /// No OS confinement available; refuses unattended execution without Full Access (`REQ-008-03` §8).
    Unavailable,
}

/// Honest platform capability description surfaced directly in the UI (`NFR-008-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxGuarantee {
    pub platform: String,
    pub level: SandboxLevel,
    pub summary: String,
    pub details: String,
    pub kernel_or_os_version: String,
    pub landlock_supported: bool,
    pub netns_supported: bool,
    pub issue_reference: Option<String>,
}

/// Categorized escape attempts blocked and recorded in the audit log (`AC-008-05`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EscapeAttemptKind {
    PathTraversal,
    SymlinkEscape,
    SensitiveHostPath,
    DisallowedEgress,
    SandboxUnavailableUnattended,
}

/// Outbound network egress allowlist enforced by the sandbox (`REQ-008-03`, `ADR-0009`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EgressAllowlist {
    pub allowed_domains: Vec<String>,
    pub allow_loopback: bool,
}

impl EgressAllowlist {
    /// Creates an allowlist permitting only the given domains (plus optional loopback).
    #[must_use]
    pub fn new(domains: impl IntoIterator<Item = String>, allow_loopback: bool) -> Self {
        Self {
            allowed_domains: domains.into_iter().collect(),
            allow_loopback,
        }
    }

    /// Evaluates whether `url` is permitted under this allowlist.
    pub fn is_url_allowed(&self, url: &str) -> Result<bool, String> {
        let host =
            extract_host(url).ok_or_else(|| format!("cannot extract hostname from URL '{url}'"))?;
        let lower = host.to_ascii_lowercase();
        if self.allow_loopback
            && matches!(lower.as_str(), "localhost" | "127.0.0.1" | "::1" | "[::1]")
        {
            return Ok(true);
        }
        for pattern in &self.allowed_domains {
            if domain_matches(pattern, &lower)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Redacts API keys, bearer tokens, and inline secret parameters before writing to logs or audit records (`NFR-008-03`).
#[must_use]
pub fn redact_secrets(input: &str) -> String {
    let mut out = input.to_string();

    // 1. Key-value secret parameters (`api_key=...`, `token=...`, `password=...`, `secret=...`).
    for key in [
        "api_key=",
        "apikey=",
        "access_token=",
        "refresh_token=",
        "token=",
        "password=",
        "passwd=",
        "secret=",
    ] {
        out = redact_kv_prefix(&out, key);
    }

    // 2. Bearer / Authorization header values.
    out = redact_after_marker(&out, "Bearer ");
    out = redact_after_marker(&out, "bearer ");

    // 3. Well-known provider token prefixes (`sk-`, `AIza`, `ghp_`, `gho_`, `github_pat_`, `xoxb-`).
    for prefix in [
        "sk-ant-",
        "sk-proj-",
        "sk-",
        "AIza",
        "ghp_",
        "gho_",
        "github_pat_",
        "xoxb-",
        "xoxp-",
    ] {
        out = redact_token_prefix(&out, prefix);
    }

    out
}

fn redact_kv_prefix(input: &str, key_lower: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let lower = input.to_ascii_lowercase();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if lower[i..].starts_with(key_lower) {
            result.push_str(&input[i..i + key_lower.len()]);
            i += key_lower.len();
            if input[i..].starts_with("[REDACTED]") {
                result.push_str("[REDACTED]");
                i += "[REDACTED]".len();
                continue;
            }
            let mut end = i;
            while end < bytes.len()
                && !matches!(
                    bytes[end],
                    b' ' | b'\t' | b'\n' | b'\r' | b'&' | b'"' | b'\'' | b',' | b'}' | b']' | b';'
                )
            {
                end += 1;
            }
            if end > i {
                result.push_str("[REDACTED]");
                i = end;
            }
        } else if let Some(ch) = input[i..].chars().next() {
            result.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    result
}

fn redact_after_marker(input: &str, marker: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if input[i..].starts_with(marker) {
            result.push_str(marker);
            i += marker.len();
            if input[i..].starts_with("[REDACTED]") {
                result.push_str("[REDACTED]");
                i += "[REDACTED]".len();
                continue;
            }
            let mut end = i;
            while end < bytes.len()
                && !matches!(
                    bytes[end],
                    b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\'' | b',' | b'}' | b']' | b';'
                )
            {
                end += 1;
            }
            if end > i {
                result.push_str("[REDACTED]");
                i = end;
            }
        } else if let Some(ch) = input[i..].chars().next() {
            result.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    result
}

fn redact_token_prefix(input: &str, prefix: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let prev_boundary = i == 0
            || !matches!(
                bytes[i - 1],
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_'
            );
        if prev_boundary && input[i..].starts_with(prefix) {
            let mut end = i + prefix.len();
            while end < bytes.len()
                && matches!(
                    bytes[end],
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' | b'.'
                )
            {
                end += 1;
            }
            // Only redact realistic secrets (>= prefix + 6 chars) to avoid clobbering ordinary text.
            if end >= i + prefix.len() + 6 {
                result.push_str("[REDACTED]");
                i = end;
                continue;
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            result.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    result
}

/// Extracts the normalized hostname from an HTTP(S)/WS(S) URL or bare `host[:port]` string.
#[must_use]
pub fn extract_host(url_or_host: &str) -> Option<String> {
    let trimmed = url_or_host.trim();
    if trimmed.is_empty() {
        return None;
    }
    let after_scheme = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    // Strip optional `user:pass@` userinfo.
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
    if host_port.is_empty() {
        return None;
    }
    if host_port.starts_with('[') {
        let end = host_port.find(']')?;
        return Some(host_port[..=end].to_ascii_lowercase());
    }
    let host = host_port.split(':').next().unwrap_or_default();
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

fn normalize_path_slashes(path: &str) -> String {
    path.replace('\\', "/")
}

fn validate_glob_pattern(pattern: &str) -> Result<(), String> {
    if pattern.trim().is_empty() {
        return Err("empty scope pattern".to_string());
    }
    // Reject unbalanced bracket classes so malformed patterns always fail closed (`REQ-008-01` §8).
    let mut open_brackets = 0usize;
    for ch in pattern.chars() {
        match ch {
            '[' => open_brackets += 1,
            ']' => {
                if open_brackets == 0 {
                    return Err(format!("unbalanced ']' in pattern '{pattern}'"));
                }
                open_brackets -= 1;
            }
            _ => {}
        }
    }
    if open_brackets != 0 {
        return Err(format!("unclosed '[' in pattern '{pattern}'"));
    }
    Ok(())
}

fn domain_matches(pattern: &str, host: &str) -> Result<bool, String> {
    let pat = pattern.trim().to_ascii_lowercase();
    if pat.is_empty() || pat.contains('/') || pat.contains(' ') {
        return Err(format!("invalid domain scope pattern '{pattern}'"));
    }
    let h = host.trim().to_ascii_lowercase();
    if let Some(suffix) = pat.strip_prefix("*.") {
        if suffix.is_empty() || suffix.contains('*') {
            return Err(format!("invalid wildcard domain '{pattern}'"));
        }
        Ok(h == suffix || h.ends_with(&format!(".{suffix}")))
    } else if pat.contains('*') {
        Err(format!(
            "unsupported wildcard placement in domain '{pattern}'"
        ))
    } else {
        Ok(h == pat)
    }
}

/// Pure wildcard matcher supporting `**` (cross-slash), `*` (single segment or any chars for commands), and `?`.
fn wildcard_match(pattern: &str, text: &str, star_crosses_slash: bool) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut memo: Vec<Vec<Option<bool>>> = vec![vec![None; t.len() + 1]; p.len() + 1];

    fn dp(
        pi: usize,
        ti: usize,
        p: &[char],
        t: &[char],
        star_crosses_slash: bool,
        memo: &mut [Vec<Option<bool>>],
    ) -> bool {
        if let Some(cached) = memo[pi][ti] {
            return cached;
        }
        let ans = if pi == p.len() {
            ti == t.len()
        } else if p[pi] == '*' {
            let is_double = pi + 1 < p.len() && p[pi + 1] == '*';
            if is_double {
                // `**` consumes zero or more characters including `/`.
                let skip = dp(pi + 2, ti, p, t, star_crosses_slash, memo)
                    || (pi + 2 < p.len()
                        && p[pi + 2] == '/'
                        && dp(pi + 3, ti, p, t, star_crosses_slash, memo));
                skip || (ti < t.len() && dp(pi, ti + 1, p, t, star_crosses_slash, memo))
            } else {
                // Single `*` matches zero or more chars (respecting `/` unless `star_crosses_slash`).
                dp(pi + 1, ti, p, t, star_crosses_slash, memo)
                    || (ti < t.len()
                        && (star_crosses_slash || t[ti] != '/')
                        && dp(pi, ti + 1, p, t, star_crosses_slash, memo))
            }
        } else if p[pi] == '?' {
            ti < t.len()
                && (star_crosses_slash || t[ti] != '/')
                && dp(pi + 1, ti + 1, p, t, star_crosses_slash, memo)
        } else {
            ti < t.len() && p[pi] == t[ti] && dp(pi + 1, ti + 1, p, t, star_crosses_slash, memo)
        };
        memo[pi][ti] = Some(ans);
        ans
    }

    dp(0, 0, &p, &t, star_crosses_slash, &mut memo)
}

fn scope_matches(scope: &RuleScope, req: &ToolCallRequest) -> Result<bool, String> {
    match scope {
        RuleScope::Any => Ok(true),
        RuleScope::PathGlob(pattern) => {
            validate_glob_pattern(pattern)?;
            let Some(ref path) = req.target_path else {
                return Ok(false);
            };
            let norm_pat = normalize_path_slashes(pattern);
            let norm_path = normalize_path_slashes(path);
            Ok(wildcard_match(&norm_pat, &norm_path, false))
        }
        RuleScope::Domain(pattern) => {
            let Some(ref url) = req.target_url else {
                // Validate domain syntax even when request has no URL only if rule targets this tool.
                let _ = domain_matches(pattern, "example.com")?;
                return Ok(false);
            };
            let host = extract_host(url)
                .ok_or_else(|| format!("unable to parse domain from URL '{url}'"))?;
            domain_matches(pattern, &host)
        }
        RuleScope::CommandPattern(pattern) => {
            validate_glob_pattern(pattern)?;
            let Some(ref cmd) = req.exact_command else {
                return Ok(false);
            };
            Ok(wildcard_match(pattern.trim(), cmd.trim(), true))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_rules_enforce_precedence_revocation_and_fail_closed() {
        let mut policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
        policy.add_rule(PermissionRule {
            rule_id: "deny-env".into(),
            tool_name: "fs_write".into(),
            decision: RuleDecision::Deny,
            scope: RuleScope::PathGlob("**/.env*".into()),
            always_allow: false,
            reason: "Refuse writing secret dotenv files".into(),
        });

        let denied_req = ToolCallRequest {
            tool_name: "fs_write".into(),
            category: ActionCategory::WriteWorkspace,
            target_path: Some("deploy/.env.production".into()),
            target_url: None,
            exact_command: None,
            unified_diff: Some("+SECRET=1".into()),
            diff_render_error: None,
        };
        let eval = policy.evaluate(&denied_req);
        assert_eq!(eval.decision, PermissionDecision::Deny);
        assert_eq!(eval.matched_rule_id.as_deref(), Some("deny-env"));

        // Grant revocable always-allow for a shell command pattern, verify Allow, then revoke.
        let grant = policy.grant_always_allow(
            "shell_exec",
            RuleScope::CommandPattern("cargo test*".into()),
            "User approved cargo test",
        );
        let shell_req = ToolCallRequest {
            tool_name: "shell_exec".into(),
            category: ActionCategory::DestructiveShell,
            target_path: None,
            target_url: None,
            exact_command: Some("cargo test --workspace".into()),
            unified_diff: None,
            diff_render_error: None,
        };
        assert_eq!(
            policy.evaluate(&shell_req).decision,
            PermissionDecision::Allow
        );
        assert!(policy.revoke_rule(&grant.rule_id));
        assert_eq!(
            policy.evaluate(&shell_req).decision,
            PermissionDecision::Prompt
        );

        // Malformed pattern fails closed (`REQ-008-01` §8).
        policy.add_rule(PermissionRule {
            rule_id: "broken-glob".into(),
            tool_name: "fs_read".into(),
            decision: RuleDecision::Allow,
            scope: RuleScope::PathGlob("src/[unclosed".into()),
            always_allow: false,
            reason: "malformed".into(),
        });
        let bad_eval = policy.evaluate(&ToolCallRequest {
            tool_name: "fs_read".into(),
            category: ActionCategory::ReadWorkspace,
            target_path: Some("src/main.rs".into()),
            target_url: None,
            exact_command: None,
            unified_diff: None,
            diff_render_error: None,
        });
        assert_eq!(bad_eval.decision, PermissionDecision::Deny);
        assert!(bad_eval.fail_closed_error.is_some());
    }

    #[test]
    fn redacts_provider_and_inline_secrets() {
        let raw = "curl -H 'Authorization: Bearer secretToken12345' https://api.example.com?api_key=myKey999 sk-ant-api03-abcdef123456 AIzaSyD1234567890";
        let redacted = redact_secrets(raw);
        assert!(!redacted.contains("secretToken12345"));
        assert!(!redacted.contains("myKey999"));
        assert!(!redacted.contains("sk-ant-api03-abcdef123456"));
        assert!(!redacted.contains("AIzaSyD1234567890"));
        assert!(redacted.contains("[REDACTED]"));
    }
}
