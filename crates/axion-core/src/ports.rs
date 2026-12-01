//! Hexagonal port traits defined in `axion-core` (ADR-0002 Stage 1, Constitution Article II.3).
//!
//! Every external side effect (persistence, secrets, AI provider calls, local/device runtimes)
//! sits behind a pure trait here so core logic can be verified with deterministic in-memory
//! fakes without pulling `redb`, `keyring`, `reqwest`, `tokio`, or `slint` into `axion-core`.

use crate::{CoreError, IdBytes};
use serde::{Deserialize, Serialize};

/// Pure key/value persistence port for metadata and opaque records.
pub trait StorePort: Send + Sync {
    /// Reads an opaque serialized record from `namespace` under `key`.
    fn get_bytes(&self, namespace: &str, key: &str) -> Result<Option<Vec<u8>>, CoreError>;

    /// Writes an opaque serialized record into `namespace` under `key`.
    fn put_bytes(&self, namespace: &str, key: &str, value: &[u8]) -> Result<(), CoreError>;

    /// Lists all session identifiers currently persisted in the store.
    fn list_session_ids(&self) -> Result<Vec<IdBytes>, CoreError>;
}

/// Pure OS-keychain secret-storage port (Constitution Article IV.2, `INV-012`).
pub trait SecretPort: Send + Sync {
    /// Stores a secret value under an opaque `secret_ref` identifier.
    fn put_secret(&self, secret_ref: &str, secret_value: &str) -> Result<(), CoreError>;

    /// Retrieves the secret value for `secret_ref`, returning `Ok(None)` if absent.
    fn get_secret(&self, secret_ref: &str) -> Result<Option<String>, CoreError>;

    /// Deletes the secret associated with `secret_ref`.
    fn delete_secret(&self, secret_ref: &str) -> Result<(), CoreError>;
}

/// Minimal pure message unit exchanged over [`ProviderPort`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderMessage {
    pub role: String,
    pub text: String,
}

/// Minimal pure completion response returned by [`ProviderPort`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCompletion {
    pub model: String,
    pub text: String,
    pub finish_reason: String,
}

/// Pure AI provider completion port (implemented by `axion-providers` adapters or test fakes).
pub trait ProviderPort: Send + Sync {
    /// Canonical provider identifier (e.g. `"openai"`, `"anthropic"`, `"gemini"`, `"ollama"`).
    fn provider_id(&self) -> &str;

    /// Executes a single completion turn against `model`.
    fn complete(
        &self,
        model: &str,
        messages: &[ProviderMessage],
    ) -> Result<ProviderCompletion, CoreError>;
}

/// Result returned by a runtime adapter action behind [`RuntimePort`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeCommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Pure runtime-surface port (browser, desktop, mobile, office, shell).
pub trait RuntimePort: Send + Sync {
    /// Canonical runtime name (e.g. `"browser"`, `"desktop"`, `"android"`, `"ios"`, `"office"`).
    fn runtime_kind(&self) -> &str;

    /// Executes a JSON-encoded command against the runtime surface.
    fn invoke(&self, action: &str, payload_json: &str) -> Result<RuntimeCommandResult, CoreError>;
}
