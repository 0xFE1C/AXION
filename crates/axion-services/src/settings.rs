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

    /// Exports non-secret settings JSON, omitting OS-keychain credentials with an explicit
    /// manifest reason (`REQ-002-04` + §8, `AC-002-04`, `NFR-020-03`).
    pub fn export_settings_without_secrets(
        store: &AxionStore,
    ) -> Result<(SettingsExportBundle, String), ServiceError> {
        let onboarding = store.get_onboarding_state()?;
        let providers_raw = store.list_providers()?;
        let mut providers = Vec::with_capacity(providers_raw.len());
        let mut omitted = Vec::new();
        let mut models = Vec::new();

        for p in providers_raw {
            if p.secret_ref.is_some() {
                omitted.push(OmittedExportItem {
                    field: format!("provider.{}.api_key", p.provider_id),
                    reason: "Secrets stay exclusively in the OS keychain and are excluded from settings exports (REQ-002-04)."
                        .to_string(),
                });
            }
            let prov_models = store.list_models_by_provider(&p.provider_id)?;
            for m in prov_models {
                models.push(ExportedModelEntry {
                    provider_id: m.provider_id,
                    model_id: m.model_id,
                    display_name: m.display_name,
                    enabled: m.enabled,
                });
            }
            providers.push(RedactedProviderExport {
                provider_id: p.provider_id,
                display_name: p.display_name,
                base_url: p.base_url,
                enabled: p.enabled,
                secret_excluded: p.secret_ref.is_some(),
            });
        }

        let bundle = SettingsExportBundle {
            exported_at_ms: now_ms(),
            ui_language: onboarding
                .as_ref()
                .map_or_else(|| "en".to_string(), |o| o.ui_language.clone()),
            telemetry_enabled: crate::release::TelemetryConfig::default().enabled,
            providers,
            models,
            omitted_items: omitted,
        };
        let json = serde_json::to_string_pretty(&bundle).map_err(|e| {
            ServiceError::Release(crate::release::ReleaseError::Serialization(e.to_string()))
        })?;
        Ok((bundle, json))
    }
}

/// Redacted provider descriptor included in [`SettingsExportBundle`] (never contains secrets).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RedactedProviderExport {
    pub provider_id: String,
    pub display_name: String,
    pub base_url: String,
    pub enabled: bool,
    pub secret_excluded: bool,
}

/// Exportable model metadata entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExportedModelEntry {
    pub provider_id: String,
    pub model_id: String,
    pub display_name: String,
    pub enabled: bool,
}

/// Explicitly recorded omitted setting (`REQ-002-04` §8).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OmittedExportItem {
    pub field: String,
    pub reason: String,
}

/// Secret-free exportable settings payload (`REQ-002-04`, `AC-002-04`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SettingsExportBundle {
    pub exported_at_ms: i64,
    pub ui_language: String,
    pub telemetry_enabled: bool,
    pub providers: Vec<RedactedProviderExport>,
    pub models: Vec<ExportedModelEntry>,
    pub omitted_items: Vec<OmittedExportItem>,
}
