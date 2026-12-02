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

    /// Resets onboarding back to Step 1 so Settings can rerun the wizard cleanly (`REQ-002-01`).
    pub fn reset_for_rerun(store: &AxionStore) -> Result<OnboardingStateRecord, ServiceError> {
        let mut state = Self::load_or_default(store)?;
        state.completed = false;
        state.skipped = false;
        state.current_step = 1;
        state.updated_at_ms = now_ms();
        store.save_onboarding_state(&state)?;
        Ok(state)
    }

    /// Validates explicit user consent + disk/virtualization preflight before any runtime download
    /// and durably records the consent decision in `TABLE_AUDIT_LOG` (`REQ-002-03`, `AC-002-03`).
    pub fn prepare_and_record_runtime_download_consent(
        store: &AxionStore,
        manifest: &RuntimeDownloadManifest,
        preflight: &RuntimePreflightCheck,
        explicit_consent: bool,
    ) -> Result<RuntimeDownloadConsentOutcome, ServiceError> {
        if manifest.size_bytes == 0
            || manifest.source_url.trim().is_empty()
            || manifest.sha256_checksum.trim().is_empty()
            || manifest.spdx_license.trim().is_empty()
        {
            return Err(ServiceError::PermissionDenied(
                "runtime download metadata incomplete (size, source, checksum, and license required)"
                    .to_string(),
            ));
        }
        if !explicit_consent {
            return Err(ServiceError::PermissionDenied(format!(
                "explicit user consent required before downloading runtime '{}'",
                manifest.name
            )));
        }

        let disk_ok = preflight.available_disk_bytes >= preflight.required_disk_bytes;
        let fallback_notice = if !disk_ok {
            Some(format!(
                "Insufficient disk space ({} < {} bytes); free space or use an external/remote device.",
                preflight.available_disk_bytes, preflight.required_disk_bytes
            ))
        } else if !preflight.virtualization_supported {
            Some(
                "Hardware virtualization unavailable; offering software emulation or physical/remote device fallback (REQ-002-03 §8)."
                    .to_string(),
            )
        } else {
            None
        };

        let allowed_to_download = disk_ok;
        let outcome = RuntimeDownloadConsentOutcome {
            runtime_id: manifest.id.clone(),
            consent_recorded: true,
            disk_check_passed: disk_ok,
            virtualization_supported: preflight.virtualization_supported,
            allowed_to_download,
            fallback_notice: fallback_notice.clone(),
            manifest: manifest.clone(),
        };

        store.append_audit_log(
            None,
            "user",
            "runtime_download_consent",
            PermissionTier::ScopedRuntime,
            if allowed_to_download {
                "consented_and_preflight_ok"
            } else {
                "consented_but_preflight_degraded"
            },
            &format!(
                "{{\"runtime_id\":\"{}\",\"size_bytes\":{},\"source_url\":\"{}\",\"sha256\":\"{}\",\"license\":\"{}\",\"disk_ok\":{},\"virt_ok\":{}}}",
                manifest.id,
                manifest.size_bytes,
                manifest.source_url,
                manifest.sha256_checksum,
                manifest.spdx_license,
                disk_ok,
                preflight.virtualization_supported
            ),
        )?;

        Ok(outcome)
    }

    /// Runs hardware capability analysis and returns curated Ollama local models + §8 fallback
    /// for zero-key / no-subscription onboarding (`REQ-002-05`, `AC-002-05`, `AC-002-06`).
    #[must_use]
    pub fn recommend_local_models(hw: &HardwareCapabilityReport) -> LocalModelRecommendation {
        let mut curated = Vec::new();
        if hw.ram_gb >= 16 {
            curated.push(CuratedLocalModel {
                model_id: "qwen2.5-coder:14b".to_string(),
                display_name: "Qwen 2.5 Coder 14B (High Quality)".to_string(),
                min_ram_gb: 16,
                approx_size_gb: 9,
                recommended: true,
            });
        }
        if hw.ram_gb >= 8 {
            curated.push(CuratedLocalModel {
                model_id: "qwen2.5-coder:7b".to_string(),
                display_name: "Qwen 2.5 Coder 7B (Balanced)".to_string(),
                min_ram_gb: 8,
                approx_size_gb: 5,
                recommended: curated.is_empty(),
            });
        }
        if hw.ram_gb >= 4 {
            curated.push(CuratedLocalModel {
                model_id: "qwen2.5-coder:3b".to_string(),
                display_name: "Qwen 2.5 Coder 3B (Lightweight)".to_string(),
                min_ram_gb: 4,
                approx_size_gb: 2,
                recommended: curated.is_empty(),
            });
        }

        let offline_workflows_available = true;
        let fallback_plan = if curated.is_empty() {
            Some(
                "Host RAM below 4 GB for local inference; use guided Ollama/API install plan while keeping offline file, document, git, and terminal workflows active (REQ-002-05 §8)."
                    .to_string(),
            )
        } else if !hw.ollama_reachable {
            Some(
                "Ollama daemon is not running yet; start `ollama serve` or install from https://ollama.com."
                    .to_string(),
            )
        } else {
            None
        };

        LocalModelRecommendation {
            hardware: hw.clone(),
            curated_models: curated,
            offline_workflows_available,
            fallback_plan,
        }
    }
}

/// Required pre-download disclosure metadata (`REQ-002-03`, `AC-002-03`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeDownloadManifest {
    pub id: String,
    pub name: String,
    pub size_bytes: u64,
    pub source_url: String,
    pub sha256_checksum: String,
    pub spdx_license: String,
}

/// Host disk & virtualization preflight inputs (`REQ-002-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimePreflightCheck {
    pub available_disk_bytes: u64,
    pub required_disk_bytes: u64,
    pub virtualization_supported: bool,
}

/// Recorded consent & preflight outcome (`AC-002-03`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeDownloadConsentOutcome {
    pub runtime_id: String,
    pub consent_recorded: bool,
    pub disk_check_passed: bool,
    pub virtualization_supported: bool,
    pub allowed_to_download: bool,
    pub fallback_notice: Option<String>,
    pub manifest: RuntimeDownloadManifest,
}

/// Hardware capability snapshot for Ollama-first zero-key onboarding (`REQ-002-05`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareCapabilityReport {
    pub ram_gb: u32,
    pub cpu_cores: u32,
    pub has_gpu_accel: bool,
    pub ollama_reachable: bool,
}

/// Curated local model entry shown in the zero-key Ollama picker (`AC-002-05`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuratedLocalModel {
    pub model_id: String,
    pub display_name: String,
    pub min_ram_gb: u32,
    pub approx_size_gb: u32,
    pub recommended: bool,
}

/// Result of [`OnboardingService::recommend_local_models`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalModelRecommendation {
    pub hardware: HardwareCapabilityReport,
    pub curated_models: Vec<CuratedLocalModel>,
    pub offline_workflows_available: bool,
    pub fallback_plan: Option<String>,
}
