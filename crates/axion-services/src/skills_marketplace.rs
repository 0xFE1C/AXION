//! Feature 013 (`013-skills-marketplace`): Open Agent Skills folder format, lazy on-demand
//! loading, in-app authoring/editing, Ed25519-signed curated marketplace verification (`ring`),
//! offline signed registry cache, explicit review gating (no silent install/update), and sandboxed
//! script execution strictly capped by granted permissions (`REQ-013-01`..`02`, `AC-013-01`..`03`,
//! `NFR-013-01`..`04`, `ADR-0019`).

use crate::ServiceError;
use crate::sandbox::{SandboxedCommandOutput, SandboxedExecutor};
use axion_core::permissions::{
    ActionCategory, PermissionDecision, PermissionPolicy, ToolCallRequest,
};
use axion_storage::schema::{ExtensionKind, ExtensionRecord, IdBytes};
use axion_storage::{AxionStore, now_ms};
use ring::digest::{Context as Sha256Ctx, SHA256};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

/// Parsed Open Agent Skills folder metadata (`REQ-013-01`, `ADR-0019`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSkillMetadata {
    pub name: String,
    pub description: String,
    pub version: String,
    /// Advisory tool hints from `SKILL.md` frontmatter — NEVER authoritative (`ADR-0019`).
    pub advisory_allowed_tools: Vec<String>,
    pub skill_dir: PathBuf,
    pub resources: Vec<String>,
    pub scripts: Vec<String>,
}

/// Structured schema violation emitted when a skill folder is invalid (`REQ-013-01` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillLayoutViolation {
    pub skill_dir: PathBuf,
    pub enabled: bool,
    pub violation: String,
    pub fix_hint: String,
    pub fix_link: String,
}

/// Lazy on-demand loaded `SKILL.md` body + requested resource content (`AC-013-01`, `NFR-013-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadedSkillContent {
    pub metadata: AgentSkillMetadata,
    pub body_markdown: String,
    pub loaded_resources: BTreeMap<String, String>,
}

/// Signed marketplace skill entry distributed via curated Git registry (`REQ-013-02`, `ADR-0019`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketplaceSkillEntry {
    pub skill_id: String,
    pub publisher_id: String,
    pub publisher_public_key_hex: String,
    pub version: String,
    pub description: String,
    pub declared_permissions: Vec<ActionCategory>,
    pub skill_md: String,
    pub resources: BTreeMap<String, String>,
    pub scripts: BTreeMap<String, String>,
    pub payload_sha256: String,
    pub signature_hex: String,
}

/// Cryptographic trust evaluation of a marketplace entry (`NFR-013-01`, `REQ-013-02` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SignatureVerification {
    Verified { publisher_id: String },
    Revoked { reason: String },
    UnverifiedReadOnly { reason: String },
}

/// Explicit user review summary displayed prior to install or update (`NFR-013-03`, `AC-013-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillReviewSummary {
    pub skill_id: String,
    pub publisher_id: String,
    pub version: String,
    pub is_update: bool,
    pub signature: SignatureVerification,
    pub declared_permissions: Vec<ActionCategory>,
    pub execution_allowed: bool,
    pub inspection_markdown: String,
}

/// Explicit user decision after inspecting [`SkillReviewSummary`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInstallDecision {
    pub approved: bool,
    pub project_trusted: bool,
    pub granted_permissions: Vec<ActionCategory>,
}

/// Installed skill trust & permission ceiling record persisted in `AxionStore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledSkillRecord {
    pub skill_id: String,
    pub publisher_id: String,
    pub version: String,
    pub install_dir: PathBuf,
    pub signature: SignatureVerification,
    pub granted_permissions: Vec<ActionCategory>,
    pub project_trusted: bool,
    pub execution_enabled: bool,
}

/// Computes canonical SHA-256 hex digest over all files in a marketplace skill entry.
#[must_use]
pub fn compute_skill_payload_sha256(
    skill_md: &str,
    resources: &BTreeMap<String, String>,
    scripts: &BTreeMap<String, String>,
) -> String {
    let mut ctx = Sha256Ctx::new(&SHA256);
    ctx.update(b"SKILL.md\0");
    ctx.update(skill_md.as_bytes());
    for (k, v) in resources {
        ctx.update(b"\0res:");
        ctx.update(k.as_bytes());
        ctx.update(b"\0");
        ctx.update(v.as_bytes());
    }
    for (k, v) in scripts {
        ctx.update(b"\0scr:");
        ctx.update(k.as_bytes());
        ctx.update(b"\0");
        ctx.update(v.as_bytes());
    }
    encode_hex(ctx.finish().as_ref())
}

fn canonical_signing_bytes(entry: &MarketplaceSkillEntry) -> Vec<u8> {
    let mut perms: Vec<String> = entry
        .declared_permissions
        .iter()
        .map(|p| format!("{p:?}"))
        .collect();
    perms.sort();
    format!(
        "axion-skill-v1|{}|{}|{}|{}|{}",
        entry.skill_id,
        entry.publisher_id,
        entry.version,
        entry.payload_sha256,
        perms.join(",")
    )
    .into_bytes()
}

/// Signs a [`MarketplaceSkillEntry`] with a real Ed25519 key pair (`ring::signature::ED25519`).
pub fn sign_marketplace_entry_ed25519(
    entry: &mut MarketplaceSkillEntry,
    pkcs8_bytes: &[u8],
) -> Result<(), ServiceError> {
    let key_pair = Ed25519KeyPair::from_pkcs8(pkcs8_bytes)
        .map_err(|err| ServiceError::HookDenied(format!("invalid Ed25519 pkcs8 key: {err}")))?;
    entry.payload_sha256 =
        compute_skill_payload_sha256(&entry.skill_md, &entry.resources, &entry.scripts);
    entry.publisher_public_key_hex = encode_hex(key_pair.public_key().as_ref());
    let msg = canonical_signing_bytes(entry);
    let sig = key_pair.sign(&msg);
    entry.signature_hex = encode_hex(sig.as_ref());
    Ok(())
}

/// Verifies revocation list, payload SHA-256 integrity, trusted publisher key pinning, and real
/// Ed25519 signature (`NFR-013-01`, `REQ-013-02` §8, `ADR-0019`).
#[must_use]
pub fn verify_marketplace_signature(
    entry: &MarketplaceSkillEntry,
    trusted_publishers: &BTreeMap<String, String>,
    revoked_skill_ids: &BTreeSet<String>,
) -> SignatureVerification {
    if revoked_skill_ids.contains(&entry.skill_id) {
        return SignatureVerification::Revoked {
            reason: format!(
                "Skill '{}' has been revoked by registry security advisory; installation and execution refused.",
                entry.skill_id
            ),
        };
    }

    let computed_hash =
        compute_skill_payload_sha256(&entry.skill_md, &entry.resources, &entry.scripts);
    if !computed_hash.eq_ignore_ascii_case(&entry.payload_sha256) {
        return SignatureVerification::UnverifiedReadOnly {
            reason: "Skill payload SHA-256 digest mismatch; read-only inspection only.".to_string(),
        };
    }

    let Some(expected_pubkey_hex) = trusted_publishers.get(&entry.publisher_id) else {
        return SignatureVerification::UnverifiedReadOnly {
            reason: format!(
                "Publisher '{}' is not in the trusted curated registry keyring; read-only inspection only.",
                entry.publisher_id
            ),
        };
    };

    if !expected_pubkey_hex.eq_ignore_ascii_case(&entry.publisher_public_key_hex) {
        return SignatureVerification::UnverifiedReadOnly {
            reason: format!(
                "Publisher '{}' public key does not match trusted registry key; read-only inspection only.",
                entry.publisher_id
            ),
        };
    }

    let Some(pubkey_bytes) = decode_hex(&entry.publisher_public_key_hex) else {
        return SignatureVerification::UnverifiedReadOnly {
            reason: "Malformed Ed25519 public key hex.".to_string(),
        };
    };
    let Some(sig_bytes) = decode_hex(&entry.signature_hex) else {
        return SignatureVerification::UnverifiedReadOnly {
            reason: "Malformed Ed25519 signature hex.".to_string(),
        };
    };

    let msg = canonical_signing_bytes(entry);
    let verifier = UnparsedPublicKey::new(&ED25519, &pubkey_bytes);
    if verifier.verify(&msg, &sig_bytes).is_ok() {
        SignatureVerification::Verified {
            publisher_id: entry.publisher_id.clone(),
        }
    } else {
        SignatureVerification::UnverifiedReadOnly {
            reason: "Ed25519 signature verification failed; read-only inspection only.".to_string(),
        }
    }
}

/// Validates an open Agent Skills folder layout (`SKILL.md` YAML frontmatter + allowed subdirs).
/// Returns [`SkillLayoutViolation`] with exact schema reason and fix path on error (`REQ-013-01` §8).
pub fn validate_skill_folder(skill_dir: &Path) -> Result<AgentSkillMetadata, SkillLayoutViolation> {
    let make_err = |violation: String, fix_hint: String| SkillLayoutViolation {
        skill_dir: skill_dir.to_path_buf(),
        enabled: false,
        violation,
        fix_hint,
        fix_link: format!("file://{}", skill_dir.join("SKILL.md").display()),
    };

    if !skill_dir.is_dir() {
        return Err(make_err(
            "Skill path is not a directory.".to_string(),
            "Create a skill folder containing SKILL.md with name and description frontmatter."
                .to_string(),
        ));
    }
    let skill_md_path = skill_dir.join("SKILL.md");
    if !skill_md_path.is_file() {
        return Err(make_err(
            "Missing required SKILL.md manifest inside skill folder.".to_string(),
            "Add SKILL.md with YAML frontmatter (`name` and `description`).".to_string(),
        ));
    }
    let raw = std::fs::read_to_string(&skill_md_path).map_err(|err| {
        make_err(
            format!("Failed to read SKILL.md: {err}"),
            "Check file permissions.".into(),
        )
    })?;

    let trimmed = raw.trim_start();
    let Some(rest) = trimmed.strip_prefix("---") else {
        return Err(make_err(
            "SKILL.md is missing opening YAML frontmatter delimiter (`---`).".to_string(),
            "Start SKILL.md with `---\\nname: my-skill\\ndescription: ...\\n---`.".to_string(),
        ));
    };
    let Some(end_idx) = rest.find("\n---") else {
        return Err(make_err(
            "SKILL.md has unterminated YAML frontmatter (missing closing `---`).".to_string(),
            "Close the YAML frontmatter block with `---` on its own line.".to_string(),
        ));
    };

    let header = &rest[..end_idx];
    let mut name = String::new();
    let mut description = String::new();
    let mut version = String::from("1.0.0");
    let mut advisory_allowed_tools = Vec::new();

    for line in header.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            match key {
                "name" => name = val.to_string(),
                "description" => description = val.to_string(),
                "version" => version = val.to_string(),
                "allowed-tools" => {
                    advisory_allowed_tools = val
                        .trim_start_matches('[')
                        .trim_end_matches(']')
                        .split(',')
                        .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                _ => {}
            }
        }
    }

    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(make_err(
            format!(
                "Invalid or missing frontmatter `name` ('{name}'); must be lowercase alphanumeric/kebab-case."
            ),
            "Set `name: your-skill-name` in SKILL.md frontmatter.".to_string(),
        ));
    }
    if description.is_empty() {
        return Err(make_err(
            "Missing required frontmatter `description` in SKILL.md.".to_string(),
            "Add a concise `description:` line in SKILL.md frontmatter.".to_string(),
        ));
    }

    let resources = list_relative_files(&skill_dir.join("resources"), "resources");
    let scripts = list_relative_files(&skill_dir.join("scripts"), "scripts");

    Ok(AgentSkillMetadata {
        name,
        description,
        version,
        advisory_allowed_tools,
        skill_dir: skill_dir.to_path_buf(),
        resources,
        scripts,
    })
}

/// Creates or edits an Agent Skill in-app, validates its layout, and indexes it in `AxionStore`
/// (`REQ-013-01`).
pub fn create_or_edit_skill(
    store: &AxionStore,
    skill_dir: &Path,
    skill_md_content: &str,
    resources: &BTreeMap<String, String>,
    scripts: &BTreeMap<String, String>,
) -> Result<AgentSkillMetadata, SkillLayoutViolation> {
    let make_err = |msg: String| SkillLayoutViolation {
        skill_dir: skill_dir.to_path_buf(),
        enabled: false,
        violation: msg,
        fix_hint: "Ensure relative paths stay inside resources/ and scripts/.".to_string(),
        fix_link: format!("file://{}", skill_dir.join("SKILL.md").display()),
    };

    std::fs::create_dir_all(skill_dir).map_err(|e| make_err(e.to_string()))?;
    std::fs::write(skill_dir.join("SKILL.md"), skill_md_content)
        .map_err(|e| make_err(e.to_string()))?;

    for (rel, body) in resources {
        ensure_safe_rel_path(rel).map_err(&make_err)?;
        let target = skill_dir.join("resources").join(rel);
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p).map_err(|e| make_err(e.to_string()))?;
        }
        std::fs::write(&target, body).map_err(|e| make_err(e.to_string()))?;
    }
    for (rel, body) in scripts {
        ensure_safe_rel_path(rel).map_err(&make_err)?;
        let target = skill_dir.join("scripts").join(rel);
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p).map_err(|e| make_err(e.to_string()))?;
        }
        std::fs::write(&target, body).map_err(|e| make_err(e.to_string()))?;
    }

    let meta = validate_skill_folder(skill_dir)?;
    let _ = store.upsert_extension(&ExtensionRecord {
        canonical_id: meta.name.clone(),
        kind: ExtensionKind::Skill,
        name: meta.name.clone(),
        version: meta.version.clone(),
        enabled: true,
        source_path: skill_dir.join("SKILL.md").display().to_string(),
        config_json: serde_json::to_string(&meta).unwrap_or_default(),
        updated_at_ms: now_ms(),
    });
    Ok(meta)
}

/// Loads `SKILL.md` markdown body and requested resource files lazily off the UI thread using
/// `tokio::fs`, blocking path traversal escapes (`AC-013-01`, `NFR-013-04`).
pub async fn load_skill_on_demand(
    skill_dir: &Path,
    requested_resources: &[&str],
) -> Result<LoadedSkillContent, ServiceError> {
    let metadata = validate_skill_folder(skill_dir).map_err(|v| {
        ServiceError::HookDenied(format!(
            "invalid skill layout: {} ({})",
            v.violation, v.fix_hint
        ))
    })?;

    let raw = tokio::fs::read_to_string(skill_dir.join("SKILL.md"))
        .await
        .map_err(|err| ServiceError::HookDenied(format!("async read SKILL.md failed: {err}")))?;
    let body_markdown = raw
        .trim_start()
        .strip_prefix("---")
        .and_then(|rest| {
            rest.find("\n---")
                .map(|idx| rest[idx + 4..].trim().to_string())
        })
        .unwrap_or_default();

    let mut loaded_resources = BTreeMap::new();
    for rel in requested_resources {
        ensure_safe_rel_path(rel).map_err(ServiceError::SandboxBlocked)?;
        let full = skill_dir.join(rel);
        let content = tokio::fs::read_to_string(&full).await.map_err(|err| {
            ServiceError::HookDenied(format!("load resource '{rel}' failed: {err}"))
        })?;
        loaded_resources.insert((*rel).to_string(), content);
    }

    Ok(LoadedSkillContent {
        metadata,
        body_markdown,
        loaded_resources,
    })
}

/// Builds the mandatory pre-install / pre-update review summary (`REQ-013-02`, `NFR-013-03`).
#[must_use]
pub fn prepare_marketplace_review(
    entry: &MarketplaceSkillEntry,
    trusted_publishers: &BTreeMap<String, String>,
    revoked_skill_ids: &BTreeSet<String>,
    is_update: bool,
) -> SkillReviewSummary {
    let signature = verify_marketplace_signature(entry, trusted_publishers, revoked_skill_ids);
    let execution_allowed = matches!(signature, SignatureVerification::Verified { .. });
    SkillReviewSummary {
        skill_id: entry.skill_id.clone(),
        publisher_id: entry.publisher_id.clone(),
        version: entry.version.clone(),
        is_update,
        signature,
        declared_permissions: entry.declared_permissions.clone(),
        execution_allowed,
        inspection_markdown: entry.skill_md.clone(),
    }
}

/// Installs or updates a marketplace skill strictly AFTER explicit user review (`NFR-013-03`,
/// `AC-013-02`, `REQ-013-02` §8, `ADR-0019`).
pub fn install_marketplace_skill(
    store: &AxionStore,
    install_root: &Path,
    entry: &MarketplaceSkillEntry,
    review: &SkillReviewSummary,
    decision: &SkillInstallDecision,
    is_project_skill: bool,
) -> Result<InstalledSkillRecord, ServiceError> {
    if !decision.approved {
        return Err(ServiceError::PermissionDenied(format!(
            "No silent install/update: user review approval is required for skill '{}' v{}.",
            entry.skill_id, entry.version
        )));
    }
    if is_project_skill && !decision.project_trusted {
        return Err(ServiceError::PermissionDenied(format!(
            "Project-level skill '{}' requires an explicit project trust decision (ADR-0019).",
            entry.skill_id
        )));
    }
    if let SignatureVerification::Revoked { ref reason } = review.signature {
        return Err(ServiceError::PermissionDenied(reason.clone()));
    }

    let execution_enabled = matches!(review.signature, SignatureVerification::Verified { .. });
    let skill_dir = install_root.join(&entry.skill_id);

    // If unverified (`REQ-013-02` §8), materialize SKILL.md for read-only inspection only — do NOT
    // enable execution or materialize executable scripts.
    let scripts_to_write = if execution_enabled {
        entry.scripts.clone()
    } else {
        BTreeMap::new()
    };
    let _meta = create_or_edit_skill(
        store,
        &skill_dir,
        &entry.skill_md,
        &entry.resources,
        &scripts_to_write,
    )
    .map_err(|v| ServiceError::HookDenied(v.violation))?;

    let installed = InstalledSkillRecord {
        skill_id: entry.skill_id.clone(),
        publisher_id: entry.publisher_id.clone(),
        version: entry.version.clone(),
        install_dir: skill_dir,
        signature: review.signature.clone(),
        granted_permissions: decision.granted_permissions.clone(),
        project_trusted: !is_project_skill || decision.project_trusted,
        execution_enabled,
    };

    store.upsert_extension(&ExtensionRecord {
        canonical_id: format!("marketplace:{}", entry.skill_id),
        kind: ExtensionKind::Skill,
        name: entry.skill_id.clone(),
        version: entry.version.clone(),
        enabled: execution_enabled,
        source_path: installed.install_dir.display().to_string(),
        config_json: serde_json::to_string(&installed).unwrap_or_default(),
        updated_at_ms: now_ms(),
    })?;

    Ok(installed)
}

/// Executes a skill script strictly inside [`SandboxedExecutor`] while enforcing signature
/// verification and the granted permission ceiling (`AC-013-02`, `AC-013-03`, `NFR-013-01`, `NFR-013-02`).
#[allow(clippy::too_many_arguments)]
pub fn execute_skill_script(
    store: &AxionStore,
    session_id: Option<IdBytes>,
    skill: &InstalledSkillRecord,
    script_command: &str,
    requested_category: ActionCategory,
    session_policy: &PermissionPolicy,
    sandbox: &SandboxedExecutor,
    timeout_ms: u64,
) -> Result<SandboxedCommandOutput, ServiceError> {
    // 1. Refuse execution if signature was not verified (`NFR-013-01`, `REQ-013-02` §8).
    if !skill.execution_enabled
        || !matches!(skill.signature, SignatureVerification::Verified { .. })
    {
        let reason = format!(
            "Refused script execution for skill '{}': signature is not verified (read-only inspection only).",
            skill.skill_id
        );
        let _ = store.append_audit_log(
            session_id,
            &format!("skill:{}", skill.skill_id),
            "skill_script_unverified",
            session_policy.tier,
            "deny",
            &json!({"reason": reason, "skill_id": skill.skill_id}).to_string(),
        );
        return Err(ServiceError::PermissionDenied(reason));
    }

    // 2. Enforce strict granted-permission ceiling (`AC-013-03`: skill can NEVER exceed granted permissions).
    if !skill.granted_permissions.contains(&requested_category) {
        let reason = format!(
            "Skill '{}' attempted permission escalation ({requested_category:?}) beyond granted set {:?}.",
            skill.skill_id, skill.granted_permissions
        );
        let _ = store.append_audit_log(
            session_id,
            &format!("skill:{}", skill.skill_id),
            "skill_permission_escalation",
            session_policy.tier,
            "deny",
            &json!({
                "skill_id": skill.skill_id,
                "requested_category": requested_category,
                "granted": skill.granted_permissions,
                "reason": reason
            })
            .to_string(),
        );
        return Err(ServiceError::PermissionDenied(reason));
    }

    // 3. Also enforce active session `PermissionPolicy`.
    let req = ToolCallRequest {
        tool_name: format!("skill:{}", skill.skill_id),
        category: requested_category,
        target_path: None,
        target_url: None,
        exact_command: Some(script_command.to_string()),
        unified_diff: None,
        diff_render_error: None,
    };
    let eval = session_policy.evaluate(&req);
    if eval.decision == PermissionDecision::Deny {
        let _ = store.append_audit_log(
            session_id,
            &format!("skill:{}", skill.skill_id),
            "skill_policy_deny",
            session_policy.tier,
            "deny",
            &json!({"reason": eval.reason}).to_string(),
        );
        return Err(ServiceError::PermissionDenied(eval.reason));
    }

    // 4. Execute strictly inside `SandboxedExecutor` (`NFR-013-02`).
    sandbox.execute_shell(
        store,
        session_id,
        session_policy.tier,
        script_command,
        &BTreeMap::new(),
        None,
        timeout_ms,
    )
}

/// Offline cache storing verified signed marketplace entries (`ADR-0019`, §7 offline cache).
#[derive(Debug, Clone)]
pub struct OfflineMarketplaceCache {
    cache_file: PathBuf,
}

impl OfflineMarketplaceCache {
    #[must_use]
    pub fn new(cache_file: PathBuf) -> Self {
        Self { cache_file }
    }

    /// Persists only cryptographically verified entries into the offline cache.
    pub fn save_verified_entries(
        &self,
        entries: &[MarketplaceSkillEntry],
        trusted_publishers: &BTreeMap<String, String>,
        revoked_skill_ids: &BTreeSet<String>,
    ) -> Result<usize, ServiceError> {
        let verified: Vec<&MarketplaceSkillEntry> = entries
            .iter()
            .filter(|e| {
                matches!(
                    verify_marketplace_signature(e, trusted_publishers, revoked_skill_ids),
                    SignatureVerification::Verified { .. }
                )
            })
            .collect();
        if let Some(p) = self.cache_file.parent() {
            std::fs::create_dir_all(p).map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        }
        let bytes = serde_json::to_vec_pretty(&verified)
            .map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        std::fs::write(&self.cache_file, bytes)
            .map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        Ok(verified.len())
    }

    /// Loads cached signed entries when the online registry is offline.
    pub fn load_cached_entries(&self) -> Result<Vec<MarketplaceSkillEntry>, ServiceError> {
        if !self.cache_file.exists() {
            return Ok(Vec::new());
        }
        let raw = std::fs::read(&self.cache_file)
            .map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        serde_json::from_slice(&raw).map_err(|err| ServiceError::HookDenied(err.to_string()))
    }
}

fn ensure_safe_rel_path(rel: &str) -> Result<(), String> {
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(format!(
            "absolute path '{rel}' rejected inside skill folder"
        ));
    }
    for comp in p.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(format!(
                "path traversal '{rel}' rejected inside skill folder"
            ));
        }
    }
    Ok(())
}

fn list_relative_files(dir: &Path, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in entries.flatten() {
        if e.path().is_file()
            && let Some(name) = e.file_name().to_str()
        {
            out.push(format!("{prefix}/{name}"));
        }
    }
    out.sort();
    out
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    let b = hex.as_bytes();
    if !b.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 2);
    let mut i = 0;
    while i < b.len() {
        let pair = std::str::from_utf8(&b[i..i + 2]).ok()?;
        out.push(u8::from_str_radix(pair, 16).ok()?);
        i += 2;
    }
    Some(out)
}
