//! 5-step persisted Onboarding controller (`T006`, `04-uiux.md` Screen 2).

use crate::{AppRoute, ServiceError};
use axion_providers::gateway::AiGateway;
use axion_providers::ir::{ConnectionTestResult, ProviderConfigInput};
use axion_providers::keychain::{SecretStore, save_provider_with_secret};
use axion_storage::schema::{
    DomainPack, ModelRecord, OnboardingStateRecord, PermissionTier, ThemeMode, WorkspaceRecord,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use std::path::Path;

/// Stateless service driving persisted 5-step onboarding transitions in `redb`.
pub struct OnboardingService;

impl OnboardingService {
    /// Loads existing onboarding progress from `TABLE_META`, or initializes Step 1 defaults.
    pub fn load_or_default(store: &AxionStore) -> Result<OnboardingStateRecord, ServiceError> {
        if let Some(existing) = store.get_onboarding_state()? {
            return Ok(existing);
        }
        let default_name = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_else(|_| "Builder".to_string());
        Ok(OnboardingStateRecord {
            completed: false,
            skipped: false,
            current_step: 1,
            display_name: default_name,
            ui_language: "en".to_string(),
            theme_mode: ThemeMode::ObsidianDark,
            default_workspace_id: None,
            domain_focus_packs: vec![DomainPack::Coding],
            default_permission_tier: PermissionTier::WorkspaceWrite,
            updated_at_ms: now_ms(),
        })
    }

    /// Persists Step 1 (Profile, Language, Theme) and advances to Step 2.
    pub fn save_step_1(
        store: &AxionStore,
        display_name: String,
        ui_language: String,
        theme_mode: ThemeMode,
    ) -> Result<OnboardingStateRecord, ServiceError> {
        let mut state = Self::load_or_default(store)?;
        state.display_name = if display_name.trim().is_empty() {
            "Builder".to_string()
        } else {
            display_name.trim().to_string()
        };
        state.ui_language = ui_language;
        state.theme_mode = theme_mode;
        state.current_step = state.current_step.max(2);
        state.updated_at_ms = now_ms();
        store.save_onboarding_state(&state)?;
        Ok(state)
    }

    /// Persists Step 2 (First AI Provider -> OS Keychain + `redb`), tests connection,
    /// registers discovered models, and advances to Step 3.
    pub async fn save_step_2_provider(
        store: &AxionStore,
        secrets: &dyn SecretStore,
        gateway: &AiGateway,
        input: ProviderConfigInput,
    ) -> Result<(OnboardingStateRecord, ConnectionTestResult), ServiceError> {
        let record = save_provider_with_secret(store, secrets, input)?;
        let endpoint = AiGateway::endpoint_from_record(&record);
        let probe = gateway.test_connection(&endpoint).await;

        let mut updated_rec = record;
        updated_rec.last_health_ok = Some(probe.ok);
        updated_rec.last_health_checked_ms = Some(now_ms());
        store.upsert_provider(&updated_rec)?;

        for model_id in &probe.discovered_models {
            store.upsert_model(&ModelRecord {
                provider_id: updated_rec.provider_id.clone(),
                model_id: model_id.clone(),
                display_name: model_id.clone(),
                enabled: true,
                context_window_tokens: 128_000,
                max_output_tokens: 8_192,
                supports_vision: model_id.contains("vision")
                    || model_id.contains("claude")
                    || model_id.contains("gpt-4")
                    || model_id.contains("gemini"),
                supports_tools: true,
                supports_reasoning: model_id.contains("o3")
                    || model_id.contains("r1")
                    || model_id.contains("thinking")
                    || model_id.contains("sonnet")
                    || model_id.contains("gemini-2.5"),
                supports_prompt_caching: updated_rec.provider_id == "anthropic",
                supports_stateful_responses: updated_rec.provider_id == "openai",
            })?;
        }

        let mut state = Self::load_or_default(store)?;
        state.current_step = state.current_step.max(3);
        state.updated_at_ms = now_ms();
        store.save_onboarding_state(&state)?;
        Ok((state, probe))
    }

    /// Persists Step 3 (Optional default workspace + domain focus packs) and advances to Step 4.
    pub fn save_step_3_workspace(
        store: &AxionStore,
        workspace_path: Option<String>,
        domain_focus_packs: Vec<DomainPack>,
    ) -> Result<OnboardingStateRecord, ServiceError> {
        let mut state = Self::load_or_default(store)?;
        if let Some(path_str) = workspace_path
            && !path_str.trim().is_empty()
        {
            let path = Path::new(path_str.trim());
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Workspace")
                .to_string();
            let ws_id = next_ulid_bytes();
            let now = now_ms();
            let ws = WorkspaceRecord {
                workspace_id: ws_id,
                name,
                root_path: path_str.trim().to_string(),
                git_initialized: path.join(".git").exists(),
                default_branch: None,
                focus_packs: domain_focus_packs.clone(),
                project_scripts: vec![],
                created_at_ms: now,
                last_opened_at_ms: now,
            };
            store.upsert_workspace(&ws)?;
            state.default_workspace_id = Some(ws_id);
        }
        state.domain_focus_packs = domain_focus_packs;
        state.current_step = state.current_step.max(4);
        state.updated_at_ms = now_ms();
        store.save_onboarding_state(&state)?;
        Ok(state)
    }

    /// Persists Step 4 (Optional runtimes & safety default permission tier) and advances to Step 5.
    pub fn save_step_4_safety(
        store: &AxionStore,
        default_permission_tier: PermissionTier,
    ) -> Result<OnboardingStateRecord, ServiceError> {
        let mut state = Self::load_or_default(store)?;
        state.default_permission_tier = default_permission_tier;
        state.current_step = 5;
        state.updated_at_ms = now_ms();
        store.save_onboarding_state(&state)?;
        Ok(state)
    }

    /// Finalizes or skips onboarding and returns the destination [`AppRoute::Home`].
    pub fn finish(store: &AxionStore, skipped: bool) -> Result<AppRoute, ServiceError> {
        let mut state = Self::load_or_default(store)?;
        state.skipped = skipped;
        state.completed = !skipped;
        state.updated_at_ms = now_ms();
        store.save_onboarding_state(&state)?;
        Ok(AppRoute::Home)
    }
}
