//! Pure domain & hexagonal port contract tests for `axion-core` (ADR-0002 Stage 1).
//!
//! Runs with zero `slint`, `redb`, `tokio`, `reqwest`, or adapter crates in the dependency graph.

use axion_core::ipc::{UI_COMMAND_CHANNEL_CAPACITY, UiCommand, resolve_shortcut_command};
use axion_core::permissions::{ActionCategory, PermissionDecision, evaluate_permission};
use axion_core::ports::{
    ProviderCompletion, ProviderMessage, ProviderPort, RuntimeCommandResult, RuntimePort,
    SecretPort, StorePort,
};
use axion_core::{AppRoute, CoreError, ExecutionMode, IdBytes, PermissionTier, ThemeMode};
use std::collections::BTreeMap;
use std::sync::Mutex;

struct FakeStore {
    kv: Mutex<BTreeMap<(String, String), Vec<u8>>>,
    sessions: Vec<IdBytes>,
}

impl StorePort for FakeStore {
    fn get_bytes(&self, namespace: &str, key: &str) -> Result<Option<Vec<u8>>, CoreError> {
        let guard = self
            .kv
            .lock()
            .map_err(|err| CoreError::adapter("AXION_ERR_STORAGE_LOCK", err.to_string()))?;
        Ok(guard
            .get(&(namespace.to_string(), key.to_string()))
            .cloned())
    }

    fn put_bytes(&self, namespace: &str, key: &str, value: &[u8]) -> Result<(), CoreError> {
        let mut guard = self
            .kv
            .lock()
            .map_err(|err| CoreError::adapter("AXION_ERR_STORAGE_LOCK", err.to_string()))?;
        guard.insert((namespace.to_string(), key.to_string()), value.to_vec());
        Ok(())
    }

    fn list_session_ids(&self) -> Result<Vec<IdBytes>, CoreError> {
        Ok(self.sessions.clone())
    }
}

struct FakeSecrets {
    items: Mutex<BTreeMap<String, String>>,
}

impl SecretPort for FakeSecrets {
    fn put_secret(&self, secret_ref: &str, secret_value: &str) -> Result<(), CoreError> {
        let mut guard = self
            .items
            .lock()
            .map_err(|err| CoreError::adapter("AXION_ERR_KEYCHAIN", err.to_string()))?;
        guard.insert(secret_ref.to_string(), secret_value.to_string());
        Ok(())
    }

    fn get_secret(&self, secret_ref: &str) -> Result<Option<String>, CoreError> {
        let guard = self
            .items
            .lock()
            .map_err(|err| CoreError::adapter("AXION_ERR_KEYCHAIN", err.to_string()))?;
        Ok(guard.get(secret_ref).cloned())
    }

    fn delete_secret(&self, secret_ref: &str) -> Result<(), CoreError> {
        let mut guard = self
            .items
            .lock()
            .map_err(|err| CoreError::adapter("AXION_ERR_KEYCHAIN", err.to_string()))?;
        guard.remove(secret_ref);
        Ok(())
    }
}

struct FakeProvider;

impl ProviderPort for FakeProvider {
    fn provider_id(&self) -> &str {
        "fake-openai"
    }

    fn complete(
        &self,
        model: &str,
        messages: &[ProviderMessage],
    ) -> Result<ProviderCompletion, CoreError> {
        Ok(ProviderCompletion {
            model: model.to_string(),
            text: format!("echo:{}", messages.len()),
            finish_reason: "stop".to_string(),
        })
    }
}

struct FakeRuntime;

impl RuntimePort for FakeRuntime {
    fn runtime_kind(&self) -> &str {
        "fake-desktop"
    }

    fn invoke(&self, action: &str, _payload_json: &str) -> Result<RuntimeCommandResult, CoreError> {
        Ok(RuntimeCommandResult {
            exit_code: 0,
            stdout: format!("ok:{action}"),
            stderr: String::new(),
        })
    }
}

#[test]
fn pure_permissions_and_shortcuts_work_without_adapters() {
    assert_eq!(UI_COMMAND_CHANNEL_CAPACITY, 256);
    assert_eq!(
        evaluate_permission(PermissionTier::ReadOnly, ActionCategory::ReadWorkspace),
        PermissionDecision::Allow
    );
    assert_eq!(
        evaluate_permission(PermissionTier::ReadOnly, ActionCategory::WriteWorkspace),
        PermissionDecision::Deny
    );
    assert_eq!(
        evaluate_permission(
            PermissionTier::WorkspaceWrite,
            ActionCategory::DestructiveShell
        ),
        PermissionDecision::Prompt
    );

    let session_id = [7u8; 16];
    assert_eq!(
        resolve_shortcut_command(
            "Ctrl+Shift+Esc",
            Some(session_id),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::HardwareKillSwitchTriggered)
    );
    assert_eq!(
        resolve_shortcut_command(
            "Ctrl+,",
            None,
            ExecutionMode::Standard,
            PermissionTier::ReadOnly
        ),
        Some(UiCommand::NavigateRoute(AppRoute::Settings))
    );
}

#[test]
fn pure_ports_and_error_codes_are_testable_in_memory() -> Result<(), CoreError> {
    let store = FakeStore {
        kv: Mutex::new(BTreeMap::new()),
        sessions: vec![[1u8; 16]],
    };
    store.put_bytes("meta", "theme", b"obsidian_dark")?;
    assert_eq!(
        store.get_bytes("meta", "theme")?,
        Some(b"obsidian_dark".to_vec())
    );
    assert_eq!(store.list_session_ids()?.len(), 1);

    let secrets = FakeSecrets {
        items: Mutex::new(BTreeMap::new()),
    };
    secrets.put_secret("axion:provider:test", "test-placeholder")?;
    assert_eq!(
        secrets.get_secret("axion:provider:test")?,
        Some("test-placeholder".to_string())
    );
    secrets.delete_secret("axion:provider:test")?;
    assert_eq!(secrets.get_secret("axion:provider:test")?, None);

    let provider = FakeProvider;
    assert_eq!(provider.provider_id(), "fake-openai");
    let completion = provider.complete(
        "gpt-test",
        &[ProviderMessage {
            role: "user".to_string(),
            text: "ping".to_string(),
        }],
    )?;
    assert_eq!(completion.text, "echo:1");

    let runtime = FakeRuntime;
    assert_eq!(runtime.runtime_kind(), "fake-desktop");
    assert_eq!(runtime.invoke("probe", "{}")?.stdout, "ok:probe");

    let err = CoreError::adapter("AXION_ERR_STORAGE_CORRUPT", "checksum mismatch");
    assert_eq!(err.code(), "AXION_ERR_STORAGE_CORRUPT");
    assert_eq!(
        serde_json::to_string(&ThemeMode::ObsidianDark)
            .map_err(|e| CoreError::adapter("AXION_ERR_SERDE", e.to_string()))?,
        "\"ObsidianDark\""
    );
    Ok(())
}
