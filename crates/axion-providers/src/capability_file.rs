//! Signed, Versioned Capability File (`Feature 005`, `REQ-005-05`, `REQ-005-06`,
//! `AC-005-05`, `AC-005-06`, `ADR-0021`, `ADR-0026`).
//!
//! Delivers provider ladder configs (L0–L5 only; L6/L7 & shim rules permanently forbidden),
//! OAuth PKCE constants, and versioned request fingerprint templates inside a canonical JSON
//! payload verified with Ed25519 (`ring::signature`). Invalid, expired, or downgraded files
//! never replace a good `redb` cache and never brick offline operation.

use crate::ProviderError;
use axion_storage::AxionStore;
use axion_storage::schema::PermissionTier;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair as _, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const CAPABILITY_CACHE_META_KEY: &str = "capability_file:last_verified_json";
const CAPABILITY_ISSUE_URL: &str = "https://github.com/0xFE1C/AXION/issues/1";

/// Supported account connection levels (`ADR-0007`, `ADR-0026`).
///
/// L6 (connectivity shim) and L7 (browser account transport) are permanently removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionLevel {
    L0OfficialOAuth,
    L1OfficialApiKey,
    L2ManualCapture,
    L3CliSubprocess,
    L4PkceOAuth,
    L5ReadOnlyReuse,
}

impl ConnectionLevel {
    /// Returns all six supported ladder levels in canonical display order (L0–L5).
    #[must_use]
    pub const fn all_supported() -> [Self; 6] {
        [
            Self::L0OfficialOAuth,
            Self::L1OfficialApiKey,
            Self::L2ManualCapture,
            Self::L3CliSubprocess,
            Self::L4PkceOAuth,
            Self::L5ReadOnlyReuse,
        ]
    }

    /// Short level code (`L0`..`L5`).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::L0OfficialOAuth => "L0",
            Self::L1OfficialApiKey => "L1",
            Self::L2ManualCapture => "L2",
            Self::L3CliSubprocess => "L3",
            Self::L4PkceOAuth => "L4",
            Self::L5ReadOnlyReuse => "L5",
        }
    }

    /// Human-readable label for the Connection Center UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::L0OfficialOAuth => "L0 Official OAuth",
            Self::L1OfficialApiKey => "L1 Official API Key",
            Self::L2ManualCapture => "L2 Guided Manual Capture",
            Self::L3CliSubprocess => "L3 Managed CLI / ACP Subprocess",
            Self::L4PkceOAuth => "L4 Reimplemented PKCE OAuth",
            Self::L5ReadOnlyReuse => "L5 Read-Only Credential Reuse",
        }
    }

    /// Indicates whether enabling this level requires mandatory plain-language disclosure (`REQ-005-09`).
    #[must_use]
    pub const fn is_non_official(self) -> bool {
        matches!(self, Self::L4PkceOAuth | Self::L5ReadOnlyReuse)
    }
}

/// Versioned request header fingerprint template per `(provider, level)` (`REQ-005-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionedFingerprint {
    pub provider_id: String,
    pub level: ConnectionLevel,
    pub version: String,
    pub headers: BTreeMap<String, String>,
    pub fragile: bool,
}

/// OAuth PKCE client configuration sourced exclusively from the signed capability file (`REQ-005-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuthPkceConfig {
    pub provider_id: String,
    pub level: ConnectionLevel,
    pub client_id: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub scopes: Vec<String>,
    pub dynamic_registration_supported: bool,
}

/// Per-provider ladder declaration inside [`CapabilityFile`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCapabilityEntry {
    pub provider_id: String,
    pub display_name: String,
    pub release_blocking: bool,
    pub supported_levels: Vec<ConnectionLevel>,
    pub source_url: String,
    pub last_verified_date: String,
}

/// Canonical unsigned payload of the AXION capability file (`ADR-0021`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityFile {
    pub schema_version: u32,
    pub revision: u64,
    pub issued_at_unix: i64,
    pub expires_at_unix: i64,
    pub providers: Vec<ProviderCapabilityEntry>,
    pub fingerprints: Vec<VersionedFingerprint>,
    pub oauth_configs: Vec<OAuthPkceConfig>,
}

/// Detached Ed25519 signature envelope transporting a [`CapabilityFile`] (`ADR-0021`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedCapabilityEnvelope {
    pub key_id: String,
    pub payload_json: String,
    pub signature_b64: String,
}

/// Outcome of loading or updating the active capability file (`ADR-0021`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityLoadOutcome {
    pub file: CapabilityFile,
    pub source: CapabilitySource,
    pub health_warning: Option<String>,
}

/// Provenance of the currently active [`CapabilityFile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilitySource {
    VerifiedRemoteUpdate,
    LastVerifiedCache,
    CompiledInDefault,
}

impl CapabilityFile {
    /// Validates structural invariants and enforces ADR-0026 prohibition on L6/L7/shim fields.
    pub fn validate(&self, raw_json_opt: Option<&str>) -> Result<(), ProviderError> {
        if self.schema_version == 0 {
            return Err(ProviderError::InvalidConfig(
                "capability file schema_version must be >= 1".into(),
            ));
        }
        if self.expires_at_unix <= self.issued_at_unix {
            return Err(ProviderError::InvalidConfig(
                "capability file expires_at_unix must be after issued_at_unix".into(),
            ));
        }
        if self.providers.is_empty() {
            return Err(ProviderError::InvalidConfig(
                "capability file must declare at least one provider".into(),
            ));
        }
        if let Some(raw) = raw_json_opt {
            let lower = raw.to_ascii_lowercase();
            for forbidden in [
                "\"l6\"",
                "\"l7\"",
                "shim_rules",
                "storagestate",
                "cookie_capture",
                "localstorage_token",
            ] {
                if lower.contains(forbidden) {
                    return Err(ProviderError::InvalidConfig(format!(
                        "capability file rejected by ADR-0026: forbidden field '{forbidden}'"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Looks up the versioned fingerprint for `(provider_id, level)` (`REQ-005-06`).
    #[must_use]
    pub fn fingerprint_for(
        &self,
        provider_id: &str,
        level: ConnectionLevel,
    ) -> Option<&VersionedFingerprint> {
        self.fingerprints
            .iter()
            .find(|f| f.provider_id.eq_ignore_ascii_case(provider_id) && f.level == level)
    }

    /// Looks up the OAuth PKCE constants for `(provider_id, level)` (`REQ-005-05`).
    #[must_use]
    pub fn oauth_config_for(
        &self,
        provider_id: &str,
        level: ConnectionLevel,
    ) -> Option<&OAuthPkceConfig> {
        self.oauth_configs
            .iter()
            .find(|o| o.provider_id.eq_ignore_ascii_case(provider_id) && o.level == level)
    }
}

/// Returns the compiled-in default capability file used offline when no cache exists (`ADR-0021`).
#[must_use]
pub fn compiled_in_default_capability_file() -> CapabilityFile {
    use ConnectionLevel as L;
    CapabilityFile {
        schema_version: 1,
        revision: 1,
        issued_at_unix: 1_796_083_200,  // 2026-12-01T00:00:00Z
        expires_at_unix: 1_827_619_200, // 2027-12-01T00:00:00Z
        providers: vec![
            ProviderCapabilityEntry {
                provider_id: "openai".into(),
                display_name: "OpenAI / ChatGPT".into(),
                release_blocking: true,
                supported_levels: vec![
                    L::L0OfficialOAuth,
                    L::L1OfficialApiKey,
                    L::L2ManualCapture,
                    L::L3CliSubprocess,
                    L::L4PkceOAuth,
                    L::L5ReadOnlyReuse,
                ],
                source_url: "https://platform.openai.com/docs".into(),
                last_verified_date: "2026-12-01".into(),
            },
            ProviderCapabilityEntry {
                provider_id: "anthropic".into(),
                display_name: "Anthropic / Claude".into(),
                release_blocking: true,
                supported_levels: vec![
                    L::L1OfficialApiKey,
                    L::L2ManualCapture,
                    L::L3CliSubprocess,
                    L::L4PkceOAuth,
                    L::L5ReadOnlyReuse,
                ],
                source_url: "https://docs.anthropic.com/en/api".into(),
                last_verified_date: "2026-12-01".into(),
            },
            ProviderCapabilityEntry {
                provider_id: "gemini".into(),
                display_name: "Google / Gemini / Antigravity".into(),
                release_blocking: true,
                supported_levels: vec![L::L1OfficialApiKey, L::L2ManualCapture, L::L3CliSubprocess],
                source_url: "https://ai.google.dev/gemini-api/docs".into(),
                last_verified_date: "2026-12-01".into(),
            },
            ProviderCapabilityEntry {
                provider_id: "openrouter".into(),
                display_name: "OpenRouter".into(),
                release_blocking: true,
                supported_levels: vec![L::L0OfficialOAuth, L::L1OfficialApiKey, L::L2ManualCapture],
                source_url: "https://openrouter.ai/docs".into(),
                last_verified_date: "2026-12-01".into(),
            },
            ProviderCapabilityEntry {
                provider_id: "ollama".into(),
                display_name: "Ollama (Local)".into(),
                release_blocking: true,
                supported_levels: vec![L::L1OfficialApiKey, L::L2ManualCapture],
                source_url: "https://github.com/ollama/ollama".into(),
                last_verified_date: "2026-12-01".into(),
            },
            ProviderCapabilityEntry {
                provider_id: "copilot".into(),
                display_name: "GitHub Copilot".into(),
                release_blocking: false,
                supported_levels: vec![L::L0OfficialOAuth, L::L2ManualCapture, L::L3CliSubprocess],
                source_url: "https://docs.github.com/en/copilot".into(),
                last_verified_date: "2026-12-01".into(),
            },
            ProviderCapabilityEntry {
                provider_id: "kimi".into(),
                display_name: "Kimi / Moonshot AI".into(),
                release_blocking: false,
                supported_levels: vec![L::L0OfficialOAuth, L::L2ManualCapture, L::L3CliSubprocess],
                source_url: "https://platform.moonshot.ai/docs".into(),
                last_verified_date: "2026-12-01".into(),
            },
            ProviderCapabilityEntry {
                provider_id: "zai".into(),
                display_name: "Z.ai / Zhipu GLM".into(),
                release_blocking: false,
                supported_levels: vec![L::L1OfficialApiKey, L::L2ManualCapture],
                source_url: "https://docs.z.ai/guides/llm/glm-4.5".into(),
                last_verified_date: "2026-12-01".into(),
            },
            ProviderCapabilityEntry {
                provider_id: "token-harbor".into(),
                display_name: "Token Harbor (Deferred / Custom Adapter)".into(),
                release_blocking: false,
                supported_levels: vec![L::L2ManualCapture],
                source_url: "https://github.com/0xFE1C/AXION".into(),
                last_verified_date: "2026-12-01".into(),
            },
        ],
        fingerprints: vec![
            VersionedFingerprint {
                provider_id: "openai".into(),
                level: L::L1OfficialApiKey,
                version: "fp-openai-l1-2026.12.1".into(),
                headers: BTreeMap::from([
                    ("User-Agent".into(), "AXION-Desktop/1.0".into()),
                    ("X-Axion-Client".into(), "axion-gateway".into()),
                ]),
                fragile: false,
            },
            VersionedFingerprint {
                provider_id: "openai".into(),
                level: L::L4PkceOAuth,
                version: "fp-openai-l4-2026.12.1".into(),
                headers: BTreeMap::from([
                    ("User-Agent".into(), "AXION-Desktop/1.0 (SIWC)".into()),
                    ("Accept".into(), "text/event-stream".into()),
                ]),
                fragile: false,
            },
            VersionedFingerprint {
                provider_id: "anthropic".into(),
                level: L::L1OfficialApiKey,
                version: "fp-anthropic-l1-2026.12.1".into(),
                headers: BTreeMap::from([
                    ("anthropic-version".into(), "2023-06-01".into()),
                    ("User-Agent".into(), "AXION-Desktop/1.0".into()),
                ]),
                fragile: false,
            },
            VersionedFingerprint {
                provider_id: "gemini".into(),
                level: L::L1OfficialApiKey,
                version: "fp-gemini-l1-2026.12.1".into(),
                headers: BTreeMap::from([("User-Agent".into(), "AXION-Desktop/1.0".into())]),
                fragile: false,
            },
            VersionedFingerprint {
                provider_id: "kimi".into(),
                level: L::L2ManualCapture,
                version: "fp-kimi-l2-2026.12.1".into(),
                headers: BTreeMap::from([("User-Agent".into(), "AXION-Desktop/1.0".into())]),
                fragile: false,
            },
            VersionedFingerprint {
                provider_id: "zai".into(),
                level: L::L2ManualCapture,
                version: "fp-zai-l2-2026.12.1".into(),
                headers: BTreeMap::from([("User-Agent".into(), "AXION-Desktop/1.0".into())]),
                fragile: false,
            },
        ],
        oauth_configs: vec![
            OAuthPkceConfig {
                provider_id: "openai".into(),
                level: L::L4PkceOAuth,
                client_id: "axion-openai-siwc-public".into(),
                authorization_endpoint: "https://auth.openai.com/oauth/authorize".into(),
                token_endpoint: "https://auth.openai.com/oauth/token".into(),
                scopes: vec!["openid".into(), "profile".into(), "offline_access".into()],
                dynamic_registration_supported: true,
            },
            OAuthPkceConfig {
                provider_id: "anthropic".into(),
                level: L::L4PkceOAuth,
                client_id: "axion-anthropic-pkce-public".into(),
                authorization_endpoint: "https://claude.ai/oauth/authorize".into(),
                token_endpoint: "https://console.anthropic.com/v1/oauth/token".into(),
                scopes: vec!["user:inference".into(), "user:profile".into()],
                dynamic_registration_supported: false,
            },
            OAuthPkceConfig {
                provider_id: "openrouter".into(),
                level: L::L0OfficialOAuth,
                client_id: "axion-openrouter-pkce".into(),
                authorization_endpoint: "https://openrouter.ai/auth".into(),
                token_endpoint: "https://openrouter.ai/api/v1/auth/keys".into(),
                scopes: vec!["inference".into()],
                dynamic_registration_supported: true,
            },
        ],
    }
}

/// Signs a canonical [`CapabilityFile`] with an Ed25519 key pair (`ADR-0021`).
pub fn sign_capability_file(
    file: &CapabilityFile,
    key_id: impl Into<String>,
    pkcs8_bytes: &[u8],
) -> Result<(SignedCapabilityEnvelope, Vec<u8>), ProviderError> {
    let key_pair = Ed25519KeyPair::from_pkcs8(pkcs8_bytes)
        .map_err(|e| ProviderError::InvalidConfig(format!("invalid Ed25519 keypair: {e}")))?;
    let payload_json =
        serde_json::to_string(file).map_err(|e| ProviderError::InvalidConfig(e.to_string()))?;
    let sig = key_pair.sign(payload_json.as_bytes());
    let pub_bytes = key_pair.public_key().as_ref().to_vec();
    Ok((
        SignedCapabilityEnvelope {
            key_id: key_id.into(),
            payload_json,
            signature_b64: BASE64_STD.encode(sig.as_ref()),
        },
        pub_bytes,
    ))
}

/// Verifies an Ed25519-signed [`SignedCapabilityEnvelope`], checks expiry & monotonic revision,
/// caches it in `AxionStore`, and logs rollout in the audit log (`ADR-0021`).
///
/// If verification fails, the file is expired, or a downgrade is attempted, the existing good
/// cache (or compiled-in defaults) is preserved untouched and a health warning is returned.
pub fn verify_and_install_capability_file(
    store: &AxionStore,
    envelope: &SignedCapabilityEnvelope,
    trusted_public_key: &[u8],
    now_unix: i64,
) -> Result<CapabilityLoadOutcome, ProviderError> {
    let fallback = load_active_capability_file(store, now_unix)?;

    let sig_bytes = match BASE64_STD.decode(envelope.signature_b64.trim()) {
        Ok(b) => b,
        Err(err) => {
            return Ok(CapabilityLoadOutcome {
                file: fallback.file,
                source: fallback.source,
                health_warning: Some(format!(
                    "Rejected capability file: invalid base64 signature ({err}); kept last good copy."
                )),
            });
        }
    };

    let verifier = UnparsedPublicKey::new(&ED25519, trusted_public_key);
    if verifier
        .verify(envelope.payload_json.as_bytes(), &sig_bytes)
        .is_err()
    {
        let _ = store.append_audit_log(
            None,
            "capability-file",
            "capability_file_rejected",
            PermissionTier::ReadOnly,
            "invalid_signature",
            &serde_json::json!({ "key_id": envelope.key_id }).to_string(),
        );
        return Ok(CapabilityLoadOutcome {
            file: fallback.file,
            source: fallback.source,
            health_warning: Some(
                "Rejected capability file: Ed25519 signature verification failed; kept last good copy."
                    .into(),
            ),
        });
    }

    let parsed: CapabilityFile = match serde_json::from_str(&envelope.payload_json) {
        Ok(f) => f,
        Err(err) => {
            return Ok(CapabilityLoadOutcome {
                file: fallback.file,
                source: fallback.source,
                health_warning: Some(format!(
                    "Rejected capability file: malformed JSON ({err}); kept last good copy."
                )),
            });
        }
    };

    if let Err(err) = parsed.validate(Some(&envelope.payload_json)) {
        return Ok(CapabilityLoadOutcome {
            file: fallback.file,
            source: fallback.source,
            health_warning: Some(format!(
                "Rejected capability file: {err}; kept last good copy."
            )),
        });
    }

    if now_unix > parsed.expires_at_unix {
        return Ok(CapabilityLoadOutcome {
            file: fallback.file,
            source: fallback.source,
            health_warning: Some(format!(
                "Rejected capability file rev {}: expired at {}; kept last good copy.",
                parsed.revision, parsed.expires_at_unix
            )),
        });
    }

    if parsed.revision < fallback.file.revision {
        let active_rev = fallback.file.revision;
        return Ok(CapabilityLoadOutcome {
            file: fallback.file,
            source: fallback.source,
            health_warning: Some(format!(
                "Rejected capability file downgrade rev {} < active rev {}; kept last good copy.",
                parsed.revision, active_rev
            )),
        });
    }

    store
        .put_meta(CAPABILITY_CACHE_META_KEY, &envelope.payload_json)
        .map_err(|e| ProviderError::Network(e.to_string()))?;

    let _ = store.append_audit_log(
        None,
        "capability-file",
        "capability_file_installed",
        PermissionTier::ReadOnly,
        "installed",
        &serde_json::json!({
            "key_id": envelope.key_id,
            "revision": parsed.revision,
            "schema_version": parsed.schema_version,
        })
        .to_string(),
    );

    Ok(CapabilityLoadOutcome {
        file: parsed,
        source: CapabilitySource::VerifiedRemoteUpdate,
        health_warning: None,
    })
}

/// Loads the active capability file: last verified `redb` cache -> compiled-in defaults (`ADR-0021`).
/// Stale cached files emit a warning but NEVER brick offline operation.
pub fn load_active_capability_file(
    store: &AxionStore,
    now_unix: i64,
) -> Result<CapabilityLoadOutcome, ProviderError> {
    if let Ok(Some(cached_json)) = store.get_meta::<String>(CAPABILITY_CACHE_META_KEY)
        && let Ok(parsed) = serde_json::from_str::<CapabilityFile>(&cached_json)
        && parsed.validate(Some(&cached_json)).is_ok()
    {
        let warning = if now_unix > parsed.expires_at_unix {
            Some(format!(
                "Cached capability file rev {} is stale (expired at {}); operating offline with last verified copy.",
                parsed.revision, parsed.expires_at_unix
            ))
        } else {
            None
        };
        return Ok(CapabilityLoadOutcome {
            file: parsed,
            source: CapabilitySource::LastVerifiedCache,
            health_warning: warning,
        });
    }

    Ok(CapabilityLoadOutcome {
        file: compiled_in_default_capability_file(),
        source: CapabilitySource::CompiledInDefault,
        health_warning: None,
    })
}

/// Resolves and applies a versioned request fingerprint, logging only redacted metadata (`REQ-005-06`, `AC-005-06`).
/// If no fingerprint exists for `(provider_id, level)`, falls back to the last known good template,
/// marks it fragile, and returns an issue link (`REQ-005-06` §8).
pub fn apply_versioned_fingerprint(
    store: &AxionStore,
    cap_file: &CapabilityFile,
    provider_id: &str,
    level: ConnectionLevel,
) -> (BTreeMap<String, String>, String, bool, Option<String>) {
    if let Some(fp) = cap_file.fingerprint_for(provider_id, level) {
        let _ = store.append_audit_log(
            None,
            "fingerprint-registry",
            "fingerprint_applied",
            PermissionTier::ReadOnly,
            "ok",
            &serde_json::json!({
                "provider_id": provider_id,
                "level": level.code(),
                "fingerprint_version": fp.version,
                "header_count": fp.headers.len(),
                "fragile": fp.fragile,
            })
            .to_string(),
        );
        return (fp.headers.clone(), fp.version.clone(), fp.fragile, None);
    }

    // REQ-005-06 §8 fallback: use last known good template for provider (or generic), mark fragile, open issue link.
    let fallback_headers = cap_file
        .fingerprints
        .iter()
        .find(|f| f.provider_id.eq_ignore_ascii_case(provider_id))
        .map(|f| f.headers.clone())
        .unwrap_or_else(|| {
            BTreeMap::from([("User-Agent".to_string(), "AXION-Desktop/1.0".to_string())])
        });
    let fallback_version = format!("fp-{provider_id}-{}-fallback-fragile", level.code());
    let _ = store.append_audit_log(
        None,
        "fingerprint-registry",
        "fingerprint_fallback_fragile",
        PermissionTier::ReadOnly,
        "fragile",
        &serde_json::json!({
            "provider_id": provider_id,
            "level": level.code(),
            "fingerprint_version": fallback_version,
            "issue": CAPABILITY_ISSUE_URL,
        })
        .to_string(),
    );
    (
        fallback_headers,
        fallback_version,
        true,
        Some(CAPABILITY_ISSUE_URL.to_string()),
    )
}
