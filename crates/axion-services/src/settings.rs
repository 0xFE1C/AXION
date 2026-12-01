//! Two-Column Settings & Dual-Pane Model Settings controller (`T010`, `04-uiux.md` Screen 6).

use crate::ServiceError;
use axion_providers::gateway::AiGateway;
use axion_providers::ir::{ConnectionTestResult, ProviderConfigInput};
use axion_providers::keychain::{SecretStore, save_provider_with_secret};
use axion_storage::schema::{ModelRecord, ProviderRecord, RoleRouteRecord};
use axion_storage::{AxionStore, now_ms};

/// Structured settings navigation item for the searchable left sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsNavEntry {
    pub id: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub keywords: &'static str,
}

/// Complete settings navigation catalog matching `04-uiux.md` Screen 6.
#[must_use]
pub const fn settings_nav_catalog() -> &'static [SettingsNavEntry] {
    &[
        // Basics
        SettingsNavEntry {
            id: "general",
            group: "Basics",
            label: "General",
            keywords: "language startup profile workspace",
        },
        SettingsNavEntry {
            id: "appearance",
            group: "Basics",
            label: "Appearance",
            keywords: "theme obsidian dark light font",
        },
        SettingsNavEntry {
            id: "model_settings",
            group: "Basics",
            label: "Model Settings",
            keywords: "providers openai anthropic gemini ollama omniroute api key models",
        },
        SettingsNavEntry {
            id: "browser_use",
            group: "Basics",
            label: "Browser Use",
            keywords: "webview wry cef cdp picker element",
        },
        SettingsNavEntry {
            id: "computer_use",
            group: "Basics",
            label: "Computer Use",
            keywords: "desktop accessibility uia atspi kill-switch",
        },
        SettingsNavEntry {
            id: "mobile_devices",
            group: "Basics",
            label: "Mobile Virtual Devices",
            keywords: "android avd sdk kvm scrcpy ios simctl",
        },
        SettingsNavEntry {
            id: "remote_devices",
            group: "Basics",
            label: "Remote Devices",
            keywords: "ios bridge macos ssh webrtc cloud",
        },
        SettingsNavEntry {
            id: "shortcuts",
            group: "Basics",
            label: "Keyboard Shortcuts",
            keywords: "hotkeys keybindings ctrl+k kill switch",
        },
        // Agent Capabilities
        SettingsNavEntry {
            id: "personalization",
            group: "Agent Capabilities",
            label: "Personalization",
            keywords: "instructions tone preferences",
        },
        SettingsNavEntry {
            id: "behavior_tools",
            group: "Agent Capabilities",
            label: "Behavior & Tools",
            keywords: "permissions tier approval sandbox",
        },
        SettingsNavEntry {
            id: "memory_compaction",
            group: "Agent Capabilities",
            label: "Memory & Compaction",
            keywords: "context virtualization l1 l2 l3 checkpoint 65%",
        },
        SettingsNavEntry {
            id: "agent_teams",
            group: "Agent Capabilities",
            label: "Agent Teams",
            keywords: "blackboard mailbox architect implementer verifier",
        },
        SettingsNavEntry {
            id: "plugins",
            group: "Agent Capabilities",
            label: "Plugins",
            keywords: "marketplace extensions manifest",
        },
        SettingsNavEntry {
            id: "mcp_servers",
            group: "Agent Capabilities",
            label: "MCP Servers",
            keywords: "model context protocol stdio sse http tools",
        },
        SettingsNavEntry {
            id: "skills",
            group: "Agent Capabilities",
            label: "Skills",
            keywords: "skill.md procedural playbooks",
        },
        SettingsNavEntry {
            id: "commands",
            group: "Agent Capabilities",
            label: "Commands",
            keywords: "slash commands composer",
        },
        SettingsNavEntry {
            id: "hooks",
            group: "Agent Capabilities",
            label: "Hooks",
            keywords: "pretooluse posttooluse premerge lifecycle",
        },
        // Data & Diagnostics
        SettingsNavEntry {
            id: "storage",
            group: "Data & Diagnostics",
            label: "Storage (redb)",
            keywords: "database savepoints backup compact",
        },
        SettingsNavEntry {
            id: "analytics",
            group: "Data & Diagnostics",
            label: "Analytics",
            keywords: "tokens usage latency metrics",
        },
        SettingsNavEntry {
            id: "logs",
            group: "Data & Diagnostics",
            label: "Logs",
            keywords: "audit diagnostics tracing errors",
        },
    ]
}

/// Filters settings navigation items instantaneously by label, group, or keyword substring.
#[must_use]
pub fn filter_settings_nav(query: &str) -> Vec<&'static SettingsNavEntry> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return settings_nav_catalog().iter().collect();
    }
    settings_nav_catalog()
        .iter()
        .filter(|e| {
            e.label.to_ascii_lowercase().contains(&q)
                || e.group.to_ascii_lowercase().contains(&q)
                || e.keywords.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

/// Service backing the dual-pane Model Settings provider/model manager.
pub struct SettingsService;

impl SettingsService {
    /// Saves or updates a provider config (routing API secret exclusively to OS Keychain).
    pub fn upsert_provider(
        store: &AxionStore,
        secrets: &dyn SecretStore,
        input: ProviderConfigInput,
    ) -> Result<ProviderRecord, ServiceError> {
        Ok(save_provider_with_secret(store, secrets, input)?)
    }

    /// Lists all configured providers.
    pub fn list_providers(store: &AxionStore) -> Result<Vec<ProviderRecord>, ServiceError> {
        Ok(store.list_providers()?)
    }

    /// Saves or updates a model descriptor under a provider.
    pub fn upsert_model(store: &AxionStore, model: &ModelRecord) -> Result<(), ServiceError> {
        Ok(store.upsert_model(model)?)
    }

    /// Lists models configured under `provider_id`.
    pub fn list_models(
        store: &AxionStore,
        provider_id: &str,
    ) -> Result<Vec<ModelRecord>, ServiceError> {
        Ok(store.list_models_by_provider(provider_id)?)
    }

    /// Saves a per-role model routing override (`architect`, `compactor`, `qa_verifier`, etc.).
    pub fn upsert_role_route(
        store: &AxionStore,
        route: &RoleRouteRecord,
    ) -> Result<(), ServiceError> {
        Ok(store.upsert_role_route(route)?)
    }

    /// Runs live `Test Connection` for `provider_id`, updates health status in `redb`,
    /// and returns latency + discovered models.
    pub async fn test_provider_connection(
        store: &AxionStore,
        gateway: &AiGateway,
        provider_id: &str,
    ) -> Result<ConnectionTestResult, ServiceError> {
        let providers = store.list_providers()?;
        let Some(mut rec) = providers.into_iter().find(|p| p.provider_id == provider_id) else {
            return Ok(ConnectionTestResult {
                provider_id: provider_id.to_string(),
                model_id: None,
                ok: false,
                latency_ms: 0,
                discovered_models: vec![],
                error_code: Some("AXION_ERR_GW_NETWORK".to_string()),
                error_message: Some(format!("provider '{provider_id}' not found")),
            });
        };

        let endpoint = AiGateway::endpoint_from_record(&rec);
        let result = gateway.test_connection(&endpoint).await;
        rec.last_health_ok = Some(result.ok);
        rec.last_health_checked_ms = Some(now_ms());
        store.upsert_provider(&rec)?;
        Ok(result)
    }
}
