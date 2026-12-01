//! OS Keychain secret storage boundary enforcing `INV-012` (zero plaintext secrets on disk).

use crate::ProviderError;
use crate::ir::{ProviderConfigInput, to_storage_protocol};
use axion_storage::AxionStore;
use axion_storage::schema::ProviderRecord;
use std::collections::HashMap;
use std::sync::Mutex;

const KEYCHAIN_SERVICE: &str = "dev.axion.workbench";

/// Computes the canonical opaque OS Keychain handle stored in `ProviderRecord.secret_ref`.
#[must_use]
pub fn canonical_secret_ref(provider_id: &str) -> String {
    format!("axion.provider.{provider_id}")
}

/// Abstract secret storage contract implemented by OS Keychain (`keyring`) and test harnesses.
pub trait SecretStore: Send + Sync {
    /// Persists a secret under `secret_ref`.
    fn set_secret(&self, secret_ref: &str, secret: &str) -> Result<(), ProviderError>;

    /// Retrieves a secret by `secret_ref`, returning `Ok(None)` when absent.
    fn get_secret(&self, secret_ref: &str) -> Result<Option<String>, ProviderError>;

    /// Deletes a secret by `secret_ref`.
    fn delete_secret(&self, secret_ref: &str) -> Result<(), ProviderError>;
}

/// Production OS Keychain backend (Linux Secret Service / macOS Keychain / Windows CredMan).
#[derive(Debug, Default)]
pub struct OsKeychainStore;

impl SecretStore for OsKeychainStore {
    fn set_secret(&self, secret_ref: &str, secret: &str) -> Result<(), ProviderError> {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, secret_ref)
            .map_err(|err| ProviderError::KeychainUnavailable(err.to_string()))?;
        entry
            .set_password(secret)
            .map_err(|err| ProviderError::KeychainUnavailable(err.to_string()))
    }

    fn get_secret(&self, secret_ref: &str) -> Result<Option<String>, ProviderError> {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, secret_ref)
            .map_err(|err| ProviderError::KeychainUnavailable(err.to_string()))?;
        match entry.get_password() {
            Ok(val) => Ok(Some(val)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(ProviderError::KeychainUnavailable(err.to_string())),
        }
    }

    fn delete_secret(&self, secret_ref: &str) -> Result<(), ProviderError> {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, secret_ref)
            .map_err(|err| ProviderError::KeychainUnavailable(err.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(ProviderError::KeychainUnavailable(err.to_string())),
        }
    }
}

/// Deterministic in-memory secret store strictly for headless tests & CI environments.
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    entries: Mutex<HashMap<String, String>>,
}

impl SecretStore for MemorySecretStore {
    fn set_secret(&self, secret_ref: &str, secret: &str) -> Result<(), ProviderError> {
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.insert(secret_ref.to_string(), secret.to_string());
        Ok(())
    }

    fn get_secret(&self, secret_ref: &str) -> Result<Option<String>, ProviderError> {
        let map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(map.get(secret_ref).cloned())
    }

    fn delete_secret(&self, secret_ref: &str) -> Result<(), ProviderError> {
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.remove(secret_ref);
        Ok(())
    }
}

/// Saves a provider into `redb` while routing any write-only API key exclusively to [`SecretStore`].
pub fn save_provider_with_secret(
    store: &AxionStore,
    secrets: &dyn SecretStore,
    input: ProviderConfigInput,
) -> Result<ProviderRecord, ProviderError> {
    let secret_ref = if let Some(raw_key) = input.api_key_write_only {
        if raw_key.trim().is_empty() {
            None
        } else {
            let handle = canonical_secret_ref(&input.provider_id);
            secrets.set_secret(&handle, raw_key.trim())?;
            Some(handle)
        }
    } else {
        let existing_handle = canonical_secret_ref(&input.provider_id);
        if secrets.get_secret(&existing_handle)?.is_some() {
            Some(existing_handle)
        } else {
            None
        }
    };

    let record = ProviderRecord {
        provider_id: input.provider_id,
        display_name: input.display_name,
        is_builtin: input.is_builtin,
        enabled: input.enabled,
        base_url: input.base_url.trim_end_matches('/').to_string(),
        api_protocol: to_storage_protocol(input.protocol),
        secret_ref,
        custom_headers: input.custom_headers,
        last_health_ok: None,
        last_health_checked_ms: None,
    };

    store
        .upsert_provider(&record)
        .map_err(|err| ProviderError::Network(err.to_string()))?;
    Ok(record)
}
