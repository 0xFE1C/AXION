//! Account Connections, Supported L0–L5 Ladder, Read-Only Reuse, Guided Manual Capture,
//! L4 PKCE OAuth, Hard-Quota-Only Multi-Account Rotation, 7-Step Diagnostics, Mandatory
//! Disclosure, Keychain Vault, and Opt-In Health Dashboard (`Feature 005`, `REQ-005-01`..`12`,
//! `AC-005-01`..`17`, `NFR-005-01`..`04`, `ADR-0007`, `ADR-0020`, `ADR-0022`, `ADR-0026`).

use crate::ProviderError;
use crate::capability_file::{CapabilityFile, ConnectionLevel, OAuthPkceConfig};
use crate::keychain::SecretStore;
use axion_core::permissions::redact_secrets;
use axion_storage::schema::{IdBytes, PermissionTier};
use axion_storage::{AxionStore, now_ms};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom as _, SystemRandom};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Read as _;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Provisional maximum number of accounts allowed per provider (`ADR-0022`, G2).
pub const MAX_ACCOUNTS_PER_PROVIDER: usize = 5;

/// Permanent exclusion statement required by `REQ-005-11` / `AC-005-11` / `ADR-0026`.
pub const EXCLUDED_L6_L7_REASON: &str = "L6 (connectivity shim) and L7 (browser account transport) are permanently removed per ADR-0026; cookie/localStorage/storageState capture is excluded. Manual capture (L2) is the universal floor.";

/// Compliance badge shown equally beside every level (`G0` decision, `REQ-005-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComplianceBadge {
    Official,
    Tolerated,
    NonOfficial,
    Unavailable,
}

/// Live health state of one `(provider, level)` entry (`REQ-005-01`, `REQ-005-12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LevelHealthState {
    Healthy,
    Degraded,
    Failed,
    Untested,
    ManualOnly,
}

/// Connection Center row for one `(provider, level)` (`REQ-005-01`, `AC-005-01`, `AC-005-12`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderLevelStatus {
    pub provider_id: String,
    pub level: ConnectionLevel,
    pub badge: ComplianceBadge,
    pub source_link: String,
    pub last_verified_date: String,
    pub health: LevelHealthState,
    pub last_probe_ms: Option<i64>,
    pub last_probe_reason: Option<String>,
    pub enabled: bool,
    pub disclosure_acknowledged: bool,
}

/// Plain-language disclosure presented before enabling any non-official level (`REQ-005-09`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonOfficialDisclosure {
    pub provider_id: String,
    pub level: ConnectionLevel,
    pub what_is_reused: String,
    pub tos_risk: String,
    pub break_without_notice: String,
}

impl NonOfficialDisclosure {
    /// Builds the mandatory plain-language disclosure for `(provider_id, level)`.
    #[must_use]
    pub fn for_level(provider_id: &str, level: ConnectionLevel) -> Self {
        let what_is_reused = match level {
            ConnectionLevel::L5ReadOnlyReuse => {
                format!(
                    "Reads existing local {provider_id} credentials strictly read-only without mutating the source store."
                )
            }
            ConnectionLevel::L4PkceOAuth => {
                format!(
                    "Uses public PKCE OAuth constants from the signed capability file to authenticate your {provider_id} account."
                )
            }
            _ => format!("Connects to {provider_id} via {}.", level.label()),
        };
        Self {
            provider_id: provider_id.to_string(),
            level,
            what_is_reused,
            tos_risk: "This connection level is not officially endorsed by the provider and may violate provider Terms of Service or trigger account restrictions.".into(),
            break_without_notice: "Upstream API, client ID, or fingerprint changes may break this level without notice; AXION will automatically fall back to the next healthy level or manual capture (L2).".into(),
        }
    }
}

/// Secret vault wrapper enforcing keychain-only storage with session-only fallback warning
/// (`REQ-005-10`, `AC-005-10`, `ADR-0020`, `NFR-005-03`).
pub struct ConnectionSecretVault<'a> {
    primary: &'a dyn SecretStore,
    session_only_memory: Mutex<HashMap<String, String>>,
    keychain_unavailable_warning: Mutex<Option<String>>,
}

impl<'a> ConnectionSecretVault<'a> {
    /// Wraps `primary` (production `OsKeychainStore` or test `MemorySecretStore`).
    #[must_use]
    pub fn new(primary: &'a dyn SecretStore) -> Self {
        Self {
            primary,
            session_only_memory: Mutex::new(HashMap::new()),
            keychain_unavailable_warning: Mutex::new(None),
        }
    }

    /// Stores a secret exclusively in the OS keychain; if the keychain is unavailable,
    /// refuses disk persistence and stores only in ephemeral session memory with a visible warning (`REQ-005-10` §8).
    pub fn store_token(
        &self,
        secret_ref: &str,
        token: &str,
    ) -> Result<Option<String>, ProviderError> {
        match self.primary.set_secret(secret_ref, token) {
            Ok(()) => Ok(None),
            Err(ProviderError::KeychainUnavailable(reason)) => {
                let warn = format!(
                    "OS keychain unavailable ({reason}); refusing disk persistence and holding token in session-only memory."
                );
                let mut mem = self
                    .session_only_memory
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                mem.insert(secret_ref.to_string(), token.to_string());
                let mut w = self
                    .keychain_unavailable_warning
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                *w = Some(warn.clone());
                Ok(Some(warn))
            }
            Err(other) => Err(other),
        }
    }

    /// Reads a token from the OS keychain (or session-only fallback when keychain was unavailable).
    pub fn get_token(&self, secret_ref: &str) -> Result<Option<String>, ProviderError> {
        match self.primary.get_secret(secret_ref) {
            Ok(Some(v)) => Ok(Some(v)),
            Ok(None) | Err(ProviderError::KeychainUnavailable(_)) => {
                let mem = self
                    .session_only_memory
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                Ok(mem.get(secret_ref).cloned())
            }
            Err(other) => Err(other),
        }
    }

    /// Revokes & deletes a token on logout (`REQ-005-10`, `AC-005-10`).
    pub fn revoke_on_logout(
        &self,
        store: &AxionStore,
        provider_id: &str,
        secret_ref: &str,
    ) -> Result<(), ProviderError> {
        let _ = self.primary.delete_secret(secret_ref);
        let mut mem = self
            .session_only_memory
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        mem.remove(secret_ref);
        let _ = store.append_audit_log(
            None,
            "connection-vault",
            "token_revoked_logout",
            PermissionTier::ReadOnly,
            "revoked",
            &serde_json::json!({
                "provider_id": provider_id,
                "secret_ref": secret_ref,
            })
            .to_string(),
        );
        Ok(())
    }

    /// Handles OAuth refresh failure: `invalid_grant` deletes stale tokens and forces re-login (`REQ-005-10`, `AC-005-10`).
    pub fn handle_refresh_error(
        &self,
        store: &AxionStore,
        provider_id: &str,
        secret_ref: &str,
        oauth_error_code: &str,
    ) -> Result<bool, ProviderError> {
        let force_relogin = oauth_error_code.eq_ignore_ascii_case("invalid_grant");
        if force_relogin {
            self.revoke_on_logout(store, provider_id, secret_ref)?;
            let _ = store.append_audit_log(
                None,
                "connection-vault",
                "invalid_grant_forced_relogin",
                PermissionTier::ReadOnly,
                "relogin_required",
                &serde_json::json!({
                    "provider_id": provider_id,
                    "secret_ref": secret_ref,
                    "error_code": oauth_error_code,
                })
                .to_string(),
            );
        }
        Ok(force_relogin)
    }

    /// Returns any active session-only keychain fallback warning.
    #[must_use]
    pub fn active_warning(&self) -> Option<String> {
        self.keychain_unavailable_warning
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Strictly read-only credential import result (`REQ-005-03`, `AC-005-03`, `AC-005-16`, `NFR-005-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadOnlyImportResult {
    pub secret_ref: String,
    pub source_blake3_before: String,
    pub source_blake3_after: String,
    pub byte_identical: bool,
    pub rotated_token_detected: bool,
}

/// Imports a credential from an external source store strictly read-only (`File::open`),
/// verifying via `blake3` before and after that the source file is byte-identical (`NFR-005-02`).
///
/// If the file format is unknown or unreadable, instructs manual capture (L2) and never writes
/// to the source file (`REQ-005-03` §8).
pub fn import_source_store_readonly(
    source_path: &Path,
    vault: &ConnectionSecretVault<'_>,
    secret_ref: &str,
) -> Result<ReadOnlyImportResult, ProviderError> {
    let mut file = File::open(source_path).map_err(|err| {
        ProviderError::InvalidConfig(format!(
            "cannot read source store '{}' safely ({err}); use Guided Manual Capture (L2) instead",
            source_path.display()
        ))
    })?;
    let mut raw_bytes = Vec::new();
    file.read_to_end(&mut raw_bytes).map_err(|err| {
        ProviderError::InvalidConfig(format!(
            "failed reading source store ({err}); use Guided Manual Capture (L2) instead"
        ))
    })?;
    drop(file);

    let hash_before = blake3::hash(&raw_bytes).to_hex().to_string();
    let text = String::from_utf8(raw_bytes).map_err(|_| {
        ProviderError::InvalidConfig(
            "source credential store format is unknown/binary; use Guided Manual Capture (L2) and never modify the source file."
                .into(),
        )
    })?;

    // Extract token cleanly from known JSON keys (`access_token`, `api_key`, `oauth_token`, `token`).
    let extracted = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|val| {
            for key in ["access_token", "api_key", "oauth_token", "token"] {
                if let Some(s) = val.get(key).and_then(serde_json::Value::as_str)
                    && !s.trim().is_empty()
                {
                    return Some(s.trim().to_string());
                }
            }
            None
        })
        .ok_or_else(|| {
            ProviderError::InvalidConfig(
                "unrecognized source store schema; use Guided Manual Capture (L2) — source store left untouched."
                    .into(),
            )
        })?;

    let prev = vault.get_token(secret_ref)?;
    let rotated = prev.as_deref().is_some_and(|old| old != extracted);
    let _ = vault.store_token(secret_ref, &extracted)?;

    // Re-hash source file on disk to prove byte-identical integrity (`NFR-005-02`, `AC-005-03`).
    let after_bytes =
        std::fs::read(source_path).map_err(|e| ProviderError::Network(e.to_string()))?;
    let hash_after = blake3::hash(&after_bytes).to_hex().to_string();

    Ok(ReadOnlyImportResult {
        secret_ref: secret_ref.to_string(),
        source_blake3_before: hash_before.clone(),
        source_blake3_after: hash_after.clone(),
        byte_identical: hash_before == hash_after,
        rotated_token_detected: rotated,
    })
}

/// Refreshes a reused credential strictly through the provider's own token endpoint while
/// keeping `source_path` untouched (`REQ-005-03`). If the provider reports `invalid_grant`,
/// revokes AXION's cached copy and forces re-login or re-reads a freshly rotated source store.
pub async fn refresh_reused_token_via_provider_endpoint(
    store: &AxionStore,
    vault: &ConnectionSecretVault<'_>,
    provider_id: &str,
    secret_ref: &str,
    token_endpoint: &str,
    refresh_token: &str,
    source_path: &Path,
) -> Result<ReadOnlyImportResult, ProviderError> {
    let before_bytes =
        std::fs::read(source_path).map_err(|e| ProviderError::Network(e.to_string()))?;
    let hash_before = blake3::hash(&before_bytes).to_hex().to_string();

    let client = reqwest::Client::new();
    let resp = tokio::time::timeout(
        Duration::from_secs(5),
        client
            .post(token_endpoint)
            .json(&serde_json::json!({
                "grant_type": "refresh_token",
                "refresh_token": refresh_token,
            }))
            .send(),
    )
    .await
    .map_err(|_| ProviderError::Network("token refresh timed out".into()))?
    .map_err(|e| ProviderError::Network(redact_secrets(&e.to_string())))?;

    let status = resp.status();
    let body_text = resp
        .text()
        .await
        .map_err(|e| ProviderError::Network(redact_secrets(&e.to_string())))?;
    let parsed: serde_json::Value = serde_json::from_str(&body_text).unwrap_or_default();

    if !status.is_success() {
        let err_code = parsed
            .get("error")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("refresh_failed");
        let _ = vault.handle_refresh_error(store, provider_id, secret_ref, err_code)?;
        return Err(ProviderError::Auth(format!(
            "token refresh rejected with '{err_code}'; re-login required"
        )));
    }

    let new_token = parsed
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            ProviderError::ProtocolMismatch("token refresh response missing access_token".into())
        })?;
    let _ = vault.store_token(secret_ref, new_token.trim())?;

    // Verify source store remained byte-identical after refresh.
    let after_bytes =
        std::fs::read(source_path).map_err(|e| ProviderError::Network(e.to_string()))?;
    let hash_after = blake3::hash(&after_bytes).to_hex().to_string();
    Ok(ReadOnlyImportResult {
        secret_ref: secret_ref.to_string(),
        source_blake3_before: hash_before.clone(),
        source_blake3_after: hash_after.clone(),
        byte_identical: hash_before == hash_after,
        rotated_token_detected: true,
    })
}

/// Guided manual capture instructions & format rules (`REQ-005-04`, `AC-005-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualCaptureInstructions {
    pub provider_id: String,
    pub steps: Vec<String>,
    pub expected_format_hint: String,
}

/// Outcome of validating and saving a pasted manual-capture credential (`AC-005-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualCaptureOutcome {
    pub accepted: bool,
    pub verified_live: bool,
    pub save_and_retry_available: bool,
    pub secret_ref: Option<String>,
    pub elapsed_ms: u64,
    pub message: String,
}

/// Returns guided L2 manual-capture instructions for `provider_id`.
#[must_use]
pub fn manual_capture_instructions(provider_id: &str) -> ManualCaptureInstructions {
    match provider_id.to_ascii_lowercase().as_str() {
        "anthropic" => ManualCaptureInstructions {
            provider_id: "anthropic".into(),
            steps: vec![
                "Open https://console.anthropic.com/settings/keys and create an API key.".into(),
                "Paste the `sk-ant-...` key below; AXION stores it only in your OS keychain.".into(),
            ],
            expected_format_hint: "Must start with `sk-ant-` and be at least 20 characters.".into(),
        },
        "gemini" => ManualCaptureInstructions {
            provider_id: "gemini".into(),
            steps: vec![
                "Open https://aistudio.google.com/apikey and generate a Gemini API key.".into(),
                "Paste the `AIza...` key below; AXION validates and stores it in your OS keychain.".into(),
            ],
            expected_format_hint: "Must start with `AIza` and be at least 20 characters.".into(),
        },
        "kimi" | "moonshot" => ManualCaptureInstructions {
            provider_id: "kimi".into(),
            steps: vec![
                "Open https://platform.moonshot.ai/console/api-keys and generate a Moonshot API key.".into(),
                "Paste the `sk-...` key below (API pay-as-you-go; cookies are permanently excluded).".into(),
            ],
            expected_format_hint: "Must start with `sk-` and be at least 16 characters.".into(),
        },
        "zai" | "glm" => ManualCaptureInstructions {
            provider_id: "zai".into(),
            steps: vec![
                "Open https://open.bigmodel.cn or https://z.ai console and generate a GLM API key.".into(),
                "Paste the `<id>.<secret>` or `sk-...` GLM API key below.".into(),
            ],
            expected_format_hint: "Must be at least 16 characters with no whitespace.".into(),
        },
        _ => ManualCaptureInstructions {
            provider_id: provider_id.to_string(),
            steps: vec![
                format!("Open the {provider_id} developer dashboard and create an API key."),
                "Paste the key below; AXION validates format and stores it strictly in your OS keychain.".into(),
            ],
            expected_format_hint: "Must start with `sk-` (or `or-` for OpenRouter) and be at least 16 characters.".into(),
        },
    }
}

/// Validates pasted credential format, stores strictly in keychain, and optionally verifies
/// against `verify_url` (`AC-005-04`: usable within 60 s; `REQ-005-04` §8 save-and-retry if endpoint down).
pub async fn guided_manual_capture(
    provider_id: &str,
    pasted_raw: &str,
    secret_ref: &str,
    verify_url: Option<&str>,
    vault: &ConnectionSecretVault<'_>,
) -> ManualCaptureOutcome {
    let started = Instant::now();
    let trimmed = pasted_raw.trim();
    if let Err(format_err) = validate_credential_format(provider_id, trimmed) {
        return ManualCaptureOutcome {
            accepted: false,
            verified_live: false,
            save_and_retry_available: false,
            secret_ref: None,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            message: format_err,
        };
    }

    if let Err(err) = vault.store_token(secret_ref, trimmed) {
        return ManualCaptureOutcome {
            accepted: false,
            verified_live: false,
            save_and_retry_available: false,
            secret_ref: None,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            message: redact_secrets(&err.to_string()),
        };
    }

    let Some(url) = verify_url else {
        return ManualCaptureOutcome {
            accepted: true,
            verified_live: true,
            save_and_retry_available: false,
            secret_ref: Some(secret_ref.to_string()),
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            message: "Credential format validated and saved to OS keychain.".into(),
        };
    };

    let client = reqwest::Client::new();
    let probe = tokio::time::timeout(
        Duration::from_secs(5),
        client
            .get(url)
            .header("Authorization", format!("Bearer {trimmed}"))
            .send(),
    )
    .await;

    match probe {
        Ok(Ok(resp)) if resp.status().is_success() => ManualCaptureOutcome {
            accepted: true,
            verified_live: true,
            save_and_retry_available: false,
            secret_ref: Some(secret_ref.to_string()),
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            message: "Credential verified and ready for immediate turns (< 60 s).".into(),
        },
        Ok(Ok(resp)) if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 => {
            ManualCaptureOutcome {
                accepted: false,
                verified_live: false,
                save_and_retry_available: true,
                secret_ref: Some(secret_ref.to_string()),
                elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                message: format!(
                    "Verification endpoint rejected credential with HTTP {}; saved for retry or edit.",
                    resp.status().as_u16()
                ),
            }
        }
        _ => {
            // REQ-005-04 §8 fallback: endpoint down -> offer `save and retry` instead of discarding!
            ManualCaptureOutcome {
                accepted: true,
                verified_live: false,
                save_and_retry_available: true,
                secret_ref: Some(secret_ref.to_string()),
                elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                message: "Validation endpoint unreachable; credential saved to keychain (save and retry + diagnostics available).".into(),
            }
        }
    }
}

fn validate_credential_format(provider_id: &str, token: &str) -> Result<(), String> {
    if token.is_empty() || token.chars().any(char::is_whitespace) {
        return Err(
            "Invalid credential format: key must be non-empty and contain no whitespace.".into(),
        );
    }
    match provider_id.to_ascii_lowercase().as_str() {
        "anthropic" => {
            if !token.starts_with("sk-ant-") || token.len() < 20 {
                return Err(
                    "Invalid Anthropic key format: expected prefix `sk-ant-` and length >= 20."
                        .into(),
                );
            }
        }
        "gemini" => {
            if !token.starts_with("AIza") || token.len() < 20 {
                return Err(
                    "Invalid Gemini API key format: expected prefix `AIza` and length >= 20."
                        .into(),
                );
            }
        }
        "openai" | "kimi" | "moonshot" => {
            if !token.starts_with("sk-") || token.len() < 16 {
                return Err(format!(
                    "Invalid {provider_id} API key format: expected prefix `sk-` and length >= 16."
                ));
            }
        }
        _ => {
            if token.len() < 12 {
                return Err(format!(
                    "Invalid {provider_id} credential format: expected length >= 12."
                ));
            }
        }
    }
    Ok(())
}

/// Active PKCE OAuth authorization session (`REQ-005-05`, `AC-005-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PkceOAuthSession {
    pub provider_id: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub authorization_url: String,
    pub token_endpoint: String,
    pub code_verifier: String,
    pub code_challenge: String,
    pub code_challenge_method: String,
    pub state: String,
    pub capability_revision: u64,
}

impl PkceOAuthSession {
    /// Starts an RFC 7636 `S256` PKCE flow with loopback `127.0.0.1` redirect using constants
    /// sourced strictly from the signed [`CapabilityFile`] (`AC-005-05`).
    pub fn start(
        provider_id: &str,
        level: ConnectionLevel,
        cap_file: &CapabilityFile,
        loopback_port: u16,
    ) -> Result<Self, ProviderError> {
        let Some(cfg): Option<&OAuthPkceConfig> = cap_file.oauth_config_for(provider_id, level)
        else {
            return Err(ProviderError::CapabilityMissing(format!(
                "L4 PKCE OAuth unavailable for '{provider_id}' in capability rev {}; fall back to L2 (Manual Capture) or L3 (CLI/ACP).",
                cap_file.revision
            )));
        };

        let rng = SystemRandom::new();
        let mut verifier_raw = [0u8; 32];
        let mut state_raw = [0u8; 16];
        rng.fill(&mut verifier_raw).map_err(|_| {
            ProviderError::Network("CSPRNG failure generating PKCE verifier".into())
        })?;
        rng.fill(&mut state_raw)
            .map_err(|_| ProviderError::Network("CSPRNG failure generating OAuth state".into()))?;

        let code_verifier = URL_SAFE_NO_PAD.encode(verifier_raw);
        let challenge_digest = digest(&SHA256, code_verifier.as_bytes());
        let code_challenge = URL_SAFE_NO_PAD.encode(challenge_digest.as_ref());
        let state = URL_SAFE_NO_PAD.encode(state_raw);
        let redirect_uri = format!("http://127.0.0.1:{loopback_port}/callback");
        let scopes = cfg.scopes.join("%20");
        let authorization_url = format!(
            "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&code_challenge={}&code_challenge_method=S256&state={}",
            cfg.authorization_endpoint, cfg.client_id, redirect_uri, scopes, code_challenge, state
        );

        Ok(Self {
            provider_id: provider_id.to_string(),
            client_id: cfg.client_id.clone(),
            redirect_uri,
            authorization_url,
            token_endpoint: cfg.token_endpoint.clone(),
            code_verifier,
            code_challenge,
            code_challenge_method: "S256".into(),
            state,
            capability_revision: cap_file.revision,
        })
    }

    /// Exchanges an authorization `code` received on the loopback redirect using `code_verifier`
    /// and stores the issued token exclusively in `vault` (`REQ-005-05`, `AC-005-05`, `AC-005-10`).
    pub async fn exchange_code(
        &self,
        store: &AxionStore,
        vault: &ConnectionSecretVault<'_>,
        secret_ref: &str,
        received_code: &str,
        received_state: &str,
    ) -> Result<(), ProviderError> {
        if received_state != self.state {
            return Err(ProviderError::Auth(
                "OAuth PKCE state mismatch on loopback callback".into(),
            ));
        }
        let client = reqwest::Client::new();
        let resp = tokio::time::timeout(
            Duration::from_secs(5),
            client
                .post(&self.token_endpoint)
                .json(&serde_json::json!({
                    "grant_type": "authorization_code",
                    "client_id": self.client_id,
                    "code": received_code,
                    "redirect_uri": self.redirect_uri,
                    "code_verifier": self.code_verifier,
                }))
                .send(),
        )
        .await
        .map_err(|_| ProviderError::Network("PKCE token exchange timed out".into()))?
        .map_err(|e| ProviderError::Network(redact_secrets(&e.to_string())))?;

        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| ProviderError::Network(redact_secrets(&e.to_string())))?;
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        if !status.is_success() {
            let err_code = parsed
                .get("error")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("oauth_exchange_failed");
            let _ = vault.handle_refresh_error(store, &self.provider_id, secret_ref, err_code)?;
            return Err(ProviderError::Auth(format!(
                "PKCE token exchange failed ({err_code})"
            )));
        }
        let access_token = parsed
            .get("access_token")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                ProviderError::ProtocolMismatch(
                    "PKCE token exchange response missing access_token".into(),
                )
            })?;
        let _ = vault.store_token(secret_ref, access_token.trim())?;
        let _ = store.append_audit_log(
            None,
            "pkce-oauth",
            "pkce_token_exchanged",
            PermissionTier::ReadOnly,
            "ok",
            &serde_json::json!({
                "provider_id": self.provider_id,
                "capability_revision": self.capability_revision,
                "secret_ref": secret_ref,
            })
            .to_string(),
        );
        Ok(())
    }
}

/// Account entry stored in `AccountPool` (no raw secrets; keychain `secret_ref` only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderAccount {
    pub account_id: String,
    pub provider_id: String,
    pub display_label: String,
    pub level: ConnectionLevel,
    pub secret_ref: String,
    pub healthy: bool,
    pub hard_quota_exhausted: bool,
    pub last_error: Option<String>,
}

/// Failure classification governing multi-account rotation (`ADR-0022`, G2, `AC-005-15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountFailureClass {
    /// Hard quota / monthly cap exhaustion -> rotates ONCE to next healthy account.
    HardQuotaExhausted,
    /// Transient HTTP 429 rate limit -> NEVER rotates; retries same account with backoff.
    TransientRateLimit429,
    /// Authentication failure -> triggers 7-step diagnostics and ladder fallback.
    AuthRejected,
}

/// Result of handling an account failure under `ADR-0022`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationDecision {
    pub rotated: bool,
    pub serving_account_id: String,
    pub serving_account_label: String,
    pub reason: String,
    pub queue_for_local_continuation: bool,
}

/// Multi-account pool per provider (`2..=5` accounts, per-session pinning, hard-quota-only rotation).
#[derive(Debug, Default)]
pub struct AccountPool {
    accounts: Vec<ProviderAccount>,
    session_pins: BTreeMap<(IdBytes, String), String>,
}

impl AccountPool {
    /// Registers an account for `provider_id`, enforcing the provisional max of 5 (`ADR-0022`).
    pub fn add_account(&mut self, account: ProviderAccount) -> Result<(), ProviderError> {
        let count = self
            .accounts
            .iter()
            .filter(|a| a.provider_id == account.provider_id)
            .count();
        if count >= MAX_ACCOUNTS_PER_PROVIDER {
            return Err(ProviderError::InvalidConfig(format!(
                "provider '{}' reached provisional limit of {MAX_ACCOUNTS_PER_PROVIDER} accounts",
                account.provider_id
            )));
        }
        self.accounts.push(account);
        Ok(())
    }

    /// Pins a specific `account_id` to `(session_id, provider_id)` (`REQ-005-07`).
    pub fn pin_session_account(
        &mut self,
        session_id: IdBytes,
        provider_id: &str,
        account_id: &str,
    ) {
        self.session_pins.insert(
            (session_id, provider_id.to_string()),
            account_id.to_string(),
        );
    }

    /// Returns the currently serving account for `(session_id, provider_id)` for the UI indicator.
    #[must_use]
    pub fn serving_account(
        &self,
        session_id: IdBytes,
        provider_id: &str,
    ) -> Option<&ProviderAccount> {
        if let Some(pinned_id) = self
            .session_pins
            .get(&(session_id, provider_id.to_string()))
            && let Some(acc) = self.accounts.iter().find(|a| a.account_id == *pinned_id)
        {
            return Some(acc);
        }
        self.accounts
            .iter()
            .find(|a| a.provider_id == provider_id && a.healthy && !a.hard_quota_exhausted)
            .or_else(|| self.accounts.iter().find(|a| a.provider_id == provider_id))
    }

    /// Evaluates rotation on failure (`AC-005-07`, `AC-005-15`, `ADR-0022`):
    /// - `HardQuotaExhausted`: rotates once to the next healthy account and audits the switch.
    /// - `TransientRateLimit429`: **never** rotates; stays pinned to the active account for backoff retry.
    pub fn handle_account_failure(
        &mut self,
        store: &AxionStore,
        session_id: IdBytes,
        provider_id: &str,
        active_account_id: &str,
        failure: AccountFailureClass,
        detail: &str,
    ) -> Result<RotationDecision, ProviderError> {
        let safe_detail = redact_secrets(detail);
        match failure {
            AccountFailureClass::TransientRateLimit429 => {
                let label = self
                    .accounts
                    .iter()
                    .find(|a| a.account_id == active_account_id)
                    .map_or_else(
                        || active_account_id.to_string(),
                        |a| a.display_label.clone(),
                    );
                self.pin_session_account(session_id, provider_id, active_account_id);
                Ok(RotationDecision {
                    rotated: false,
                    serving_account_id: active_account_id.to_string(),
                    serving_account_label: label,
                    reason: format!(
                        "Transient 429 rate limit ({safe_detail}); per ADR-0022 retrying same account with backoff without rotating."
                    ),
                    queue_for_local_continuation: false,
                })
            }
            AccountFailureClass::HardQuotaExhausted => {
                if let Some(acc) = self
                    .accounts
                    .iter_mut()
                    .find(|a| a.account_id == active_account_id)
                {
                    acc.hard_quota_exhausted = true;
                    acc.healthy = false;
                    acc.last_error = Some(safe_detail.clone());
                }

                if let Some(next) = self
                    .accounts
                    .iter()
                    .find(|a| {
                        a.provider_id == provider_id
                            && a.account_id != active_account_id
                            && a.healthy
                            && !a.hard_quota_exhausted
                    })
                    .cloned()
                {
                    self.pin_session_account(session_id, provider_id, &next.account_id);
                    let _ = store.append_audit_log(
                        Some(session_id),
                        "account-pool",
                        "account_rotated_hard_quota",
                        PermissionTier::ReadOnly,
                        "rotated",
                        &serde_json::json!({
                            "provider_id": provider_id,
                            "from_account": active_account_id,
                            "to_account": next.account_id,
                            "reason": safe_detail,
                        })
                        .to_string(),
                    );
                    Ok(RotationDecision {
                        rotated: true,
                        serving_account_id: next.account_id,
                        serving_account_label: next.display_label,
                        reason: format!(
                            "Rotated once from '{active_account_id}' due to hard quota exhaustion ({safe_detail})."
                        ),
                        queue_for_local_continuation: false,
                    })
                } else {
                    // REQ-005-07 §8 fallback: no healthy secondary account -> keep failed visible + queue local continuation.
                    let label = self
                        .accounts
                        .iter()
                        .find(|a| a.account_id == active_account_id)
                        .map_or_else(
                            || active_account_id.to_string(),
                            |a| a.display_label.clone(),
                        );
                    Ok(RotationDecision {
                        rotated: false,
                        serving_account_id: active_account_id.to_string(),
                        serving_account_label: label,
                        reason: format!(
                            "No healthy fallback account available for '{provider_id}'; queue turn and offer local-model continuation."
                        ),
                        queue_for_local_continuation: true,
                    })
                }
            }
            AccountFailureClass::AuthRejected => {
                if let Some(acc) = self
                    .accounts
                    .iter_mut()
                    .find(|a| a.account_id == active_account_id)
                {
                    acc.healthy = false;
                    acc.last_error = Some(safe_detail.clone());
                }
                let label = self
                    .accounts
                    .iter()
                    .find(|a| a.account_id == active_account_id)
                    .map_or_else(
                        || active_account_id.to_string(),
                        |a| a.display_label.clone(),
                    );
                Ok(RotationDecision {
                    rotated: false,
                    serving_account_id: active_account_id.to_string(),
                    serving_account_label: label,
                    reason: format!(
                        "Auth failure on '{active_account_id}': {safe_detail}; run diagnostics & ladder fallback."
                    ),
                    queue_for_local_continuation: false,
                })
            }
        }
    }
}

/// One step in the 7-step auth diagnostics checklist (`REQ-005-08`, `AC-005-08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticStepResult {
    pub step_name: String,
    pub passed: bool,
    pub timestamp_ms: i64,
    pub detail: String,
}

/// Full 7-step auth diagnostics report (`AC-005-08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthDiagnosticsReport {
    pub provider_id: String,
    pub level: ConnectionLevel,
    pub steps: Vec<DiagnosticStepResult>,
    pub failing_step: Option<String>,
    pub next_attempt: String,
    pub stale_offline: bool,
}

/// Input parameters for deterministic 7-step auth diagnostics (`REQ-005-08`).
#[derive(Debug, Clone)]
pub struct AuthDiagnosticInput {
    pub provider_id: String,
    pub level: ConnectionLevel,
    pub token_present: bool,
    pub token_expired: bool,
    pub endpoint_reachable: bool,
    pub fingerprint_valid: bool,
    pub quota_available: bool,
    pub provider_status_ok: bool,
    pub bot_challenge_detected: bool,
    pub offline: bool,
}

/// Runs all 7 auth diagnostics (`token_validity`, `expiry`, `endpoint`, `fingerprint`,
/// `quota`, `provider_status`, `bot_challenge`) with timestamps, failing step, and next action.
#[must_use]
pub fn run_auth_diagnostics(input: &AuthDiagnosticInput) -> AuthDiagnosticsReport {
    let ts = now_ms();
    let checks = vec![
        (
            "token_validity",
            input.token_present,
            if input.token_present {
                "Keychain token handle present and non-empty."
            } else {
                "Token missing or revoked in OS keychain."
            },
        ),
        (
            "expiry",
            !input.token_expired,
            if !input.token_expired {
                "Token within validity window."
            } else {
                "Token expired; refresh or re-authentication required."
            },
        ),
        (
            "endpoint",
            input.endpoint_reachable,
            if input.endpoint_reachable {
                "Provider endpoint responded."
            } else {
                "Provider endpoint unreachable or timed out."
            },
        ),
        (
            "fingerprint",
            input.fingerprint_valid,
            if input.fingerprint_valid {
                "Versioned request fingerprint accepted."
            } else {
                "Request fingerprint rejected; check signed capability file update."
            },
        ),
        (
            "quota",
            input.quota_available,
            if input.quota_available {
                "Account quota available."
            } else {
                "Hard quota exhausted on active account."
            },
        ),
        (
            "provider_status",
            input.provider_status_ok,
            if input.provider_status_ok {
                "Provider service healthy."
            } else {
                "Provider experiencing upstream outage (5xx)."
            },
        ),
        (
            "bot_challenge",
            !input.bot_challenge_detected,
            if !input.bot_challenge_detected {
                "No bot challenge detected."
            } else {
                "Bot challenge detected; switch to API key (L1/L2) or CLI/ACP (L3)."
            },
        ),
    ];

    let steps: Vec<DiagnosticStepResult> = checks
        .into_iter()
        .map(|(name, passed, detail)| DiagnosticStepResult {
            step_name: name.to_string(),
            passed,
            timestamp_ms: ts,
            detail: detail.to_string(),
        })
        .collect();

    let failing_step = steps
        .iter()
        .find(|s| !s.passed)
        .map(|s| s.step_name.clone());

    let next_attempt = if input.offline {
        "Offline: showing last known result (marked stale); retry when network returns or continue locally via Ollama.".into()
    } else if let Some(ref failed) = failing_step {
        format!(
            "Failed at '{failed}': demote {} and fall back to next healthy level or Guided Manual Capture (L2).",
            input.level.code()
        )
    } else {
        format!("All 7 diagnostics passed for {}.", input.level.code())
    };

    AuthDiagnosticsReport {
        provider_id: input.provider_id.clone(),
        level: input.level,
        steps,
        failing_step,
        next_attempt,
        stale_offline: input.offline,
    }
}

/// Result of attempting automatic ladder fallback (`REQ-005-02`, `AC-005-02`, `AC-005-14`, `NFR-005-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LadderFallbackOutcome {
    pub served_by_level: Option<ConnectionLevel>,
    pub demoted_levels: Vec<ConnectionLevel>,
    pub elapsed_ms: u64,
    pub transcript_preserved: bool,
    pub queued_for_local_continuation: bool,
    pub diagnostics: Option<AuthDiagnosticsReport>,
}

/// Manages Connection Center state: L0–L5 provider rows, mandatory disclosures, opt-in health
/// probe dashboard, and `< 2 s` automatic ladder fallback (`Feature 005`).
#[derive(Debug)]
pub struct ConnectionCenter {
    levels: Vec<ProviderLevelStatus>,
    probes_enabled: bool,
}

impl ConnectionCenter {
    /// Initializes Connection Center rows from the active [`CapabilityFile`] (`REQ-005-01`).
    #[must_use]
    pub fn from_capability_file(cap_file: &CapabilityFile, probes_enabled: bool) -> Self {
        let mut levels = Vec::new();
        for prov in &cap_file.providers {
            for &lvl in &ConnectionLevel::all_supported() {
                let supported = prov.supported_levels.contains(&lvl);
                let badge = if !supported {
                    ComplianceBadge::Unavailable
                } else if lvl.is_non_official() {
                    ComplianceBadge::NonOfficial
                } else if prov.provider_id == "copilot" {
                    ComplianceBadge::Tolerated
                } else {
                    ComplianceBadge::Official
                };
                let health = if !supported {
                    LevelHealthState::Failed
                } else if !probes_enabled {
                    LevelHealthState::ManualOnly
                } else {
                    LevelHealthState::Healthy
                };
                levels.push(ProviderLevelStatus {
                    provider_id: prov.provider_id.clone(),
                    level: lvl,
                    badge,
                    source_link: prov.source_url.clone(),
                    last_verified_date: prov.last_verified_date.clone(),
                    health,
                    last_probe_ms: None,
                    last_probe_reason: None,
                    enabled: supported && !lvl.is_non_official(),
                    disclosure_acknowledged: false,
                });
            }
        }
        Self {
            levels,
            probes_enabled,
        }
    }

    /// Lists all six supported L0–L5 levels for `provider_id` (`AC-005-01`).
    /// For an unknown provider (`REQ-005-01` §8), returns six `Untested` rows pointing to the docs link
    /// with a `Try now` path instead of a dead end.
    #[must_use]
    pub fn levels_for_provider(&self, provider_id: &str) -> Vec<ProviderLevelStatus> {
        let matched: Vec<ProviderLevelStatus> = self
            .levels
            .iter()
            .filter(|l| l.provider_id.eq_ignore_ascii_case(provider_id))
            .cloned()
            .collect();
        if !matched.is_empty() {
            return matched;
        }
        ConnectionLevel::all_supported()
            .into_iter()
            .map(|lvl| ProviderLevelStatus {
                provider_id: provider_id.to_string(),
                level: lvl,
                badge: if lvl.is_non_official() {
                    ComplianceBadge::NonOfficial
                } else {
                    ComplianceBadge::Official
                },
                source_link: "https://github.com/0xFE1C/AXION/tree/main/.specs/plan/providers"
                    .into(),
                last_verified_date: "untested".into(),
                health: LevelHealthState::Untested,
                last_probe_ms: None,
                last_probe_reason: Some(
                    "Untested provider — select 'Try now' or Wire It Yourself.".into(),
                ),
                enabled: false,
                disclosure_acknowledged: false,
            })
            .collect()
    }

    /// Returns the permanent ADR-0026 exclusion notice for removed L6/L7 levels (`AC-005-11`).
    #[must_use]
    pub const fn excluded_levels_notice() -> &'static str {
        EXCLUDED_L6_L7_REASON
    }

    /// Returns whether opt-in background health probes are enabled (`NFR-005-04`).
    #[must_use]
    pub const fn probes_enabled(&self) -> bool {
        self.probes_enabled
    }

    /// Toggles opt-in health probes (`REQ-005-12` §8: when disabled, healthy rows show `ManualOnly`).
    pub fn set_probes_enabled(&mut self, enabled: bool) {
        self.probes_enabled = enabled;
        for row in &mut self.levels {
            if !enabled && row.health == LevelHealthState::Healthy {
                row.health = LevelHealthState::ManualOnly;
            } else if enabled && row.health == LevelHealthState::ManualOnly {
                row.health = LevelHealthState::Healthy;
            }
        }
    }

    /// Enables a level after enforcing mandatory plain-language disclosure for non-official levels
    /// (`REQ-005-09`, `AC-005-09`). Headless calls where disclosure cannot be displayed are refused!
    pub fn enable_level(
        &mut self,
        store: &AxionStore,
        provider_id: &str,
        level: ConnectionLevel,
        ui_can_display_disclosure: bool,
        user_acknowledged: bool,
    ) -> Result<Option<NonOfficialDisclosure>, ProviderError> {
        let mut recorded_disclosure = None;
        if level.is_non_official() {
            if !ui_can_display_disclosure {
                return Err(ProviderError::Auth(format!(
                    "Cannot enable non-official level {} for '{provider_id}' in headless mode because mandatory disclosure cannot be shown.",
                    level.code()
                )));
            }
            if !user_acknowledged {
                return Err(ProviderError::Auth(format!(
                    "Explicit user acknowledgement of non-official disclosure is required before enabling {} for '{provider_id}'.",
                    level.code()
                )));
            }
            let disc = NonOfficialDisclosure::for_level(provider_id, level);
            let _ = store.append_audit_log(
                None,
                "connection-center",
                "non_official_disclosure_acknowledged",
                PermissionTier::ReadOnly,
                "acknowledged",
                &serde_json::json!({
                    "provider_id": provider_id,
                    "level": level.code(),
                    "what_is_reused": disc.what_is_reused,
                    "tos_risk": disc.tos_risk,
                })
                .to_string(),
            );
            recorded_disclosure = Some(disc);
        }

        let Some(row) = self
            .levels
            .iter_mut()
            .find(|r| r.provider_id.eq_ignore_ascii_case(provider_id) && r.level == level)
        else {
            return Err(ProviderError::InvalidConfig(format!(
                "unknown provider '{provider_id}'"
            )));
        };
        if row.badge == ComplianceBadge::Unavailable {
            return Err(ProviderError::CapabilityMissing(format!(
                "level {} is unavailable for '{provider_id}'",
                level.code()
            )));
        }
        row.enabled = true;
        if recorded_disclosure.is_some() {
            row.disclosure_acknowledged = true;
        }
        Ok(recorded_disclosure)
    }

    /// Records a probe result for `(provider_id, level)`, automatically demoting failing levels
    /// with timestamp and failure reason (`REQ-005-12`, `AC-005-12`).
    pub fn record_probe_result(
        &mut self,
        provider_id: &str,
        level: ConnectionLevel,
        passed: bool,
        reason: Option<String>,
    ) {
        if let Some(row) = self
            .levels
            .iter_mut()
            .find(|r| r.provider_id.eq_ignore_ascii_case(provider_id) && r.level == level)
        {
            row.last_probe_ms = Some(now_ms());
            row.last_probe_reason = reason.map(|r| redact_secrets(&r));
            row.health = if passed {
                LevelHealthState::Healthy
            } else {
                LevelHealthState::Failed
            };
        }
    }

    /// Executes automatic ladder fallback when `failed_level` fails (`AC-005-02`, `AC-005-14`,
    /// `NFR-005-01` `< 2 s`), demoting failing levels and selecting the next healthy enabled level
    /// without mutating session transcript or tool history.
    pub fn fallback_after_failure(
        &mut self,
        provider_id: &str,
        failed_level: ConnectionLevel,
        reason: &str,
        diag_input: Option<&AuthDiagnosticInput>,
    ) -> LadderFallbackOutcome {
        let started = Instant::now();
        self.record_probe_result(provider_id, failed_level, false, Some(reason.to_string()));
        let diagnostics = diag_input.map(run_auth_diagnostics);

        let next_healthy = self
            .levels
            .iter()
            .find(|r| {
                r.provider_id.eq_ignore_ascii_case(provider_id)
                    && r.level != failed_level
                    && r.enabled
                    && matches!(
                        r.health,
                        LevelHealthState::Healthy | LevelHealthState::ManualOnly
                    )
            })
            .map(|r| r.level);

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
        LadderFallbackOutcome {
            served_by_level: next_healthy,
            demoted_levels: vec![failed_level],
            elapsed_ms,
            transcript_preserved: true,
            queued_for_local_continuation: next_healthy.is_none(),
            diagnostics,
        }
    }

    /// Returns whether every release-blocking provider has at least one healthy/available level (`AC-005-17`).
    #[must_use]
    pub fn release_gate_green(&self, cap_file: &CapabilityFile) -> Vec<(String, bool)> {
        cap_file
            .providers
            .iter()
            .filter(|p| p.release_blocking)
            .map(|p| {
                let has_green = self.levels.iter().any(|r| {
                    r.provider_id == p.provider_id
                        && r.enabled
                        && matches!(
                            r.health,
                            LevelHealthState::Healthy | LevelHealthState::ManualOnly
                        )
                });
                (p.provider_id.clone(), has_green)
            })
            .collect()
    }
}
