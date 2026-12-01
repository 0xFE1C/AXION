//! Degradation, Durable Turn Queue, Local-Model Continuation, Mid-Session Continuity,
//! Offline Tool Routing, and Reconnect Backoff Recovery (`Feature 023`, `REQ-023-01`..`04`,
//! `AC-023-01`..`05`, `NFR-023-01`..`04`, `ADR-0025`).
//!
//! Guarantees:
//! - No turn is ever silently dropped (`NFR-023-01`).
//! - All queued turns persist in `redb` (`TABLE_META`) across restarts with duplicate suppression.
//! - Retries use bounded exponential backoff (`NFR-023-02`) and preserve failed turns with diagnostics.
//! - Degradation is always explicitly projected to the UI via [`DegradationBannerState`] (`NFR-023-03`).
//! - Offline local tools (`Filesystem`, `Search`, `Shell`, `Git`, `Document`) work with zero network calls (`NFR-023-04`).

use crate::ServiceError;
use crate::checkpoints::WorkspaceCheckpointManager;
use crate::killswitch::KillSwitchCoordinator;
use crate::sandbox::SandboxedExecutor;
use crate::tools::{NativeToolRegistry, ToolDispatchOutcome, ToolFamily};
use axion_core::permissions::{PermissionPolicy, redact_secrets};
use axion_providers::WireProtocol;
use axion_providers::capabilities::ModelCapabilities;
use axion_providers::capability_file::ConnectionLevel;
use axion_providers::connections::{
    AuthDiagnosticInput, AuthDiagnosticsReport, run_auth_diagnostics,
};
use axion_providers::gateway::AiGateway;
use axion_providers::handoff::{HandoffOutcome, adapt_messages_for_target};
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderEndpoint,
};
use axion_providers::keychain::MemorySecretStore;
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, IdBytes, PermissionTier, ReasoningEffort,
};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// Default local Ollama base URL used for production auto-detection (`REQ-023-01`, `ollama.md`).
pub const DEFAULT_OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434";

/// Minimum available RAM (MiB) required before offering local-model continuation (OOM guard).
pub const MIN_LOCAL_MODEL_RAM_MIB: u64 = 4_096;

const TURN_QUEUE_META_KEY: &str = "degradation:turn_queue_json";
const OFFLINE_TOOL_QUEUE_META_KEY: &str = "degradation:offline_tool_queue_json";

/// High-level connectivity classification driven by [`probe_connectivity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectivityState {
    Online,
    Degraded,
    Offline,
}

/// Lifecycle status of a persisted [`QueuedTurn`] (`ADR-0025`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueuedTurnStatus {
    Pending,
    Retrying,
    ContinuedLocally,
    Completed,
    Cancelled,
}

/// Exponential retry backoff parameters (`NFR-023-02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetryBackoffPolicy {
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
}

impl Default for RetryBackoffPolicy {
    fn default() -> Self {
        Self {
            base_delay_ms: 500,
            max_delay_ms: 30_000,
        }
    }
}

impl RetryBackoffPolicy {
    /// Computes deterministic exponential backoff `min(base * 2^(attempt-1), max_delay_ms)`.
    #[must_use]
    pub fn delay_for_attempt(self, attempt: u32) -> u64 {
        let shift = attempt.saturating_sub(1).min(16);
        let factor = 1u64.checked_shl(shift).unwrap_or(u64::MAX);
        self.base_delay_ms
            .saturating_mul(factor)
            .min(self.max_delay_ms)
    }
}

/// One durable queued user turn stored in `redb` (`NFR-023-01`, `ADR-0025`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedTurn {
    pub queue_id: String,
    pub idempotency_key: String,
    pub session_id: IdBytes,
    pub provider_id: String,
    pub model_id: String,
    pub prompt_text: String,
    pub status: QueuedTurnStatus,
    pub attempt_count: u32,
    pub backoff_ms: u64,
    pub next_retry_after_ms: i64,
    pub last_error: Option<String>,
    pub local_continuation_model: Option<String>,
    pub local_continuation_reply: Option<String>,
    pub remote_completion_reply: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

/// Durable, duplicate-suppressing turn queue persisted in `AxionStore` (`ADR-0025`).
#[derive(Debug, Clone, Copy)]
pub struct TurnQueue<'a> {
    store: &'a AxionStore,
    backoff: RetryBackoffPolicy,
}

impl<'a> TurnQueue<'a> {
    /// Opens a durable [`TurnQueue`] backed by `store`.
    #[must_use]
    pub fn new(store: &'a AxionStore, backoff: RetryBackoffPolicy) -> Self {
        Self { store, backoff }
    }

    /// Loads every persisted queued turn across restarts.
    pub fn list_all(&self) -> Result<Vec<QueuedTurn>, ServiceError> {
        let Some(raw) = self.store.get_meta::<String>(TURN_QUEUE_META_KEY)? else {
            return Ok(Vec::new());
        };
        let items: Vec<QueuedTurn> = serde_json::from_str(&raw).map_err(|err| {
            ServiceError::Storage(axion_storage::StorageError::Codec(err.to_string()))
        })?;
        Ok(items)
    }

    /// Lists all active (non-completed, non-cancelled) turns for `session_id`.
    pub fn list_active_for_session(
        &self,
        session_id: IdBytes,
    ) -> Result<Vec<QueuedTurn>, ServiceError> {
        Ok(self
            .list_all()?
            .into_iter()
            .filter(|t| {
                t.session_id == session_id
                    && !matches!(
                        t.status,
                        QueuedTurnStatus::Completed | QueuedTurnStatus::Cancelled
                    )
            })
            .collect())
    }

    /// Enqueues a turn durably with `idempotency_key` duplicate suppression (`NFR-023-01`, `ADR-0025`).
    pub fn enqueue(
        &self,
        session_id: IdBytes,
        idempotency_key: &str,
        provider_id: &str,
        model_id: &str,
        prompt_text: &str,
        failure_reason: &str,
    ) -> Result<(QueuedTurn, bool), ServiceError> {
        let mut items = self.list_all()?;
        if let Some(existing) = items
            .iter()
            .find(|t| t.idempotency_key == idempotency_key && t.session_id == session_id)
            .cloned()
        {
            return Ok((existing, false));
        }

        let ts = now_ms();
        let queue_id = format!("qturn-{}-{}", items.len() + 1, ts);
        let safe_err = redact_secrets(failure_reason);
        let turn = QueuedTurn {
            queue_id,
            idempotency_key: idempotency_key.to_string(),
            session_id,
            provider_id: provider_id.to_string(),
            model_id: model_id.to_string(),
            prompt_text: prompt_text.to_string(),
            status: QueuedTurnStatus::Pending,
            attempt_count: 0,
            backoff_ms: self.backoff.base_delay_ms,
            next_retry_after_ms: ts,
            last_error: Some(safe_err.clone()),
            local_continuation_model: None,
            local_continuation_reply: None,
            remote_completion_reply: None,
            created_at_ms: ts,
            updated_at_ms: ts,
        };
        items.push(turn.clone());
        self.save_all(&items)?;

        let _ = self.store.append_audit_log(
            Some(session_id),
            "degradation-controller",
            "turn_queued",
            PermissionTier::ReadOnly,
            "queued",
            &serde_json::json!({
                "queue_id": turn.queue_id,
                "provider_id": provider_id,
                "model_id": model_id,
                "reason": safe_err,
            })
            .to_string(),
        );
        Ok((turn, true))
    }

    /// Records a retry failure with exponential backoff (`NFR-023-02`) and **never drops the turn** (`REQ-023-04` §8).
    pub fn record_retry_failure(
        &self,
        queue_id: &str,
        error_reason: &str,
        now_timestamp_ms: i64,
    ) -> Result<QueuedTurn, ServiceError> {
        let mut items = self.list_all()?;
        let safe_err = redact_secrets(error_reason);
        let updated = {
            let Some(turn) = items.iter_mut().find(|t| t.queue_id == queue_id) else {
                return Err(ServiceError::Storage(axion_storage::StorageError::Codec(
                    format!("unknown queued turn '{queue_id}'"),
                )));
            };
            turn.attempt_count = turn.attempt_count.saturating_add(1);
            turn.backoff_ms = self.backoff.delay_for_attempt(turn.attempt_count);
            turn.next_retry_after_ms =
                now_timestamp_ms.saturating_add(i64::try_from(turn.backoff_ms).unwrap_or(i64::MAX));
            turn.status = QueuedTurnStatus::Pending;
            turn.last_error = Some(safe_err.clone());
            turn.updated_at_ms = now_timestamp_ms;
            turn.clone()
        };
        self.save_all(&items)?;
        let _ = self.store.append_audit_log(
            Some(updated.session_id),
            "degradation-controller",
            "turn_retry_failed_kept",
            PermissionTier::ReadOnly,
            "backoff",
            &serde_json::json!({
                "queue_id": updated.queue_id,
                "attempt_count": updated.attempt_count,
                "backoff_ms": updated.backoff_ms,
                "reason": safe_err,
            })
            .to_string(),
        );
        Ok(updated)
    }

    /// Marks `queue_id` as continued locally while keeping it eligible for remote completion on reconnect.
    pub fn mark_continued_locally(
        &self,
        queue_id: &str,
        local_model: &str,
        local_reply: &str,
    ) -> Result<QueuedTurn, ServiceError> {
        let mut items = self.list_all()?;
        let ts = now_ms();
        let updated = {
            let Some(turn) = items.iter_mut().find(|t| t.queue_id == queue_id) else {
                return Err(ServiceError::Storage(axion_storage::StorageError::Codec(
                    format!("unknown queued turn '{queue_id}'"),
                )));
            };
            turn.status = QueuedTurnStatus::ContinuedLocally;
            turn.local_continuation_model = Some(local_model.to_string());
            turn.local_continuation_reply = Some(local_reply.to_string());
            turn.updated_at_ms = ts;
            turn.clone()
        };
        self.save_all(&items)?;
        Ok(updated)
    }

    /// Marks `queue_id` completed after remote resolution (`AC-023-04`, `AC-023-05`).
    pub fn mark_completed(
        &self,
        queue_id: &str,
        remote_reply: &str,
    ) -> Result<QueuedTurn, ServiceError> {
        let mut items = self.list_all()?;
        let ts = now_ms();
        let updated = {
            let Some(turn) = items.iter_mut().find(|t| t.queue_id == queue_id) else {
                return Err(ServiceError::Storage(axion_storage::StorageError::Codec(
                    format!("unknown queued turn '{queue_id}'"),
                )));
            };
            turn.status = QueuedTurnStatus::Completed;
            turn.remote_completion_reply = Some(remote_reply.to_string());
            turn.last_error = None;
            turn.updated_at_ms = ts;
            turn.clone()
        };
        self.save_all(&items)?;
        let _ = self.store.append_audit_log(
            Some(updated.session_id),
            "degradation-controller",
            "turn_queue_completed",
            PermissionTier::ReadOnly,
            "completed",
            &serde_json::json!({
                "queue_id": updated.queue_id,
                "provider_id": updated.provider_id,
            })
            .to_string(),
        );
        Ok(updated)
    }

    /// Cancels a queued turn explicitly upon user request.
    pub fn cancel(&self, queue_id: &str) -> Result<QueuedTurn, ServiceError> {
        let mut items = self.list_all()?;
        let ts = now_ms();
        let updated = {
            let Some(turn) = items.iter_mut().find(|t| t.queue_id == queue_id) else {
                return Err(ServiceError::Storage(axion_storage::StorageError::Codec(
                    format!("unknown queued turn '{queue_id}'"),
                )));
            };
            turn.status = QueuedTurnStatus::Cancelled;
            turn.updated_at_ms = ts;
            turn.clone()
        };
        self.save_all(&items)?;
        Ok(updated)
    }

    fn save_all(&self, items: &[QueuedTurn]) -> Result<(), ServiceError> {
        let encoded = serde_json::to_string(items).map_err(|err| {
            ServiceError::Storage(axion_storage::StorageError::Codec(err.to_string()))
        })?;
        self.store.put_meta(TURN_QUEUE_META_KEY, &encoded)?;
        Ok(())
    }
}

/// Host hardware snapshot used to gate local-model continuation against OOM (`023/spec.md` §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostHardwareInfo {
    pub cpu_cores: usize,
    pub available_ram_mib: u64,
}

/// Probes host CPU cores and available RAM (real `/proc/meminfo` on Linux, safe defaults elsewhere).
#[must_use]
pub fn probe_host_hardware() -> HostHardwareInfo {
    let cpu_cores = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(4);
    let available_ram_mib = probe_available_ram_mib();
    HostHardwareInfo {
        cpu_cores,
        available_ram_mib,
    }
}

fn probe_available_ram_mib() -> u64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            for prefix in ["MemAvailable:", "MemTotal:"] {
                if let Some(line) = meminfo.lines().find(|l| l.starts_with(prefix)) {
                    let kb = line
                        .split_whitespace()
                        .nth(1)
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0);
                    if kb > 0 {
                        return kb / 1024;
                    }
                }
            }
        }
        8_192
    }
    #[cfg(not(target_os = "linux"))]
    {
        8_192
    }
}

/// Local-model continuation availability offered when all remote providers fail (`REQ-023-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LocalContinuationOffer {
    Available {
        base_url: String,
        recommended_model: String,
        available_models: Vec<String>,
        banner_note: String,
    },
    HardwareInsufficient {
        available_ram_mib: u64,
        required_ram_mib: u64,
        setup_guidance: String,
    },
    NotConfigured {
        base_url: String,
        setup_guidance: String,
    },
}

/// Probes a local Ollama endpoint (`DEFAULT_OLLAMA_BASE_URL` in production, or loopback in CI)
/// and checks host hardware before offering local-model continuation (`AC-023-01`, `REQ-023-01` §8).
pub async fn probe_local_ollama(
    base_url: &str,
    hardware: HostHardwareInfo,
    timeout: Duration,
) -> LocalContinuationOffer {
    if hardware.available_ram_mib < MIN_LOCAL_MODEL_RAM_MIB {
        return LocalContinuationOffer::HardwareInsufficient {
            available_ram_mib: hardware.available_ram_mib,
            required_ram_mib: MIN_LOCAL_MODEL_RAM_MIB,
            setup_guidance: format!(
                "Host reports {} MiB available RAM (< {MIN_LOCAL_MODEL_RAM_MIB} MiB minimum for local continuation). Turn stays safely queued until remote connectivity returns.",
                hardware.available_ram_mib
            ),
        };
    }

    let trimmed = base_url.trim_end_matches('/');
    let tags_url = format!("{trimmed}/api/tags");
    let client = reqwest::Client::new();
    let probe = tokio::time::timeout(timeout, client.get(&tags_url).send()).await;

    let Ok(Ok(resp)) = probe else {
        return LocalContinuationOffer::NotConfigured {
            base_url: trimmed.to_string(),
            setup_guidance: format!(
                "No local Ollama server detected at {trimmed}. Install/start Ollama (`ollama serve && ollama pull qwen2.5-coder:7b`) or wait for automatic retry when connectivity returns; your turn remains safely queued."
            ),
        };
    };
    if !resp.status().is_success() {
        return LocalContinuationOffer::NotConfigured {
            base_url: trimmed.to_string(),
            setup_guidance: format!(
                "Local model endpoint {trimmed} returned HTTP {}. Your turn remains safely queued.",
                resp.status().as_u16()
            ),
        };
    }

    let body = resp.text().await.unwrap_or_default();
    let models: Vec<String> = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| {
            v.get("models")
                .and_then(serde_json::Value::as_array)
                .cloned()
        })
        .map(|arr| {
            arr.into_iter()
                .filter_map(|m| {
                    m.get("name")
                        .or_else(|| m.get("model"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();

    let Some(recommended) = models.first().cloned() else {
        return LocalContinuationOffer::NotConfigured {
            base_url: trimmed.to_string(),
            setup_guidance: format!(
                "Ollama at {trimmed} has no downloaded models yet. Run `ollama pull qwen2.5-coder:7b` to enable local continuation; your turn remains safely queued."
            ),
        };
    };

    LocalContinuationOffer::Available {
        base_url: trimmed.to_string(),
        recommended_model: recommended.clone(),
        available_models: models,
        banner_note: format!(
            "Local model '{recommended}' detected at {trimmed} ({} MiB RAM free). Continue locally now; remote turn stays queued for reconnect.",
            hardware.available_ram_mib
        ),
    }
}

/// Runs a queued turn against a local Ollama OpenAI-compatible endpoint (`/v1`), appending a
/// visibly tagged degraded assistant response to `store` and updating `queue` (`AC-023-05`, `NFR-023-03`).
pub async fn execute_local_continuation(
    store: &AxionStore,
    queue: &TurnQueue<'_>,
    queue_id: &str,
    ollama_base_url: &str,
    model_id: &str,
) -> Result<(QueuedTurn, String), ServiceError> {
    let items = queue.list_all()?;
    let Some(turn) = items.into_iter().find(|t| t.queue_id == queue_id) else {
        return Err(ServiceError::Storage(axion_storage::StorageError::Codec(
            format!("unknown queued turn '{queue_id}'"),
        )));
    };

    let mem = Arc::new(MemorySecretStore::default());
    let gw = AiGateway::new(mem)?;
    let endpoint = ProviderEndpoint {
        provider_id: "ollama".to_string(),
        display_name: "Ollama (Local Fallback)".to_string(),
        base_url: format!("{}/v1", ollama_base_url.trim_end_matches('/')),
        protocol: WireProtocol::OpenAiChatCompletions,
        secret_ref: None,
        custom_headers: BTreeMap::new(),
    };
    let req = CanonicalRequest {
        provider_id: "ollama".to_string(),
        model_id: model_id.to_string(),
        system_prompt: Some(
            "You are serving a degraded local continuation while remote providers are offline."
                .into(),
        ),
        system_cache_control: false,
        previous_response_id: None,
        messages: vec![CanonicalMessage {
            role: MessageRole::User,
            parts: vec![ContentPart::Text {
                text: turn.prompt_text.clone(),
            }],
            cache_breakpoint: false,
        }],
        tools: vec![],
        reasoning_effort: ReasoningEffort::Off,
        reasoning_budget_tokens: None,
        max_output_tokens: Some(256),
        temperature: None,
        stream: true,
        background: false,
    };

    let (tx, mut rx) = mpsc::channel(64);
    gw.stream_request(&endpoint, &req, tx).await?;
    let mut reply = String::new();
    while let Some(ev) = rx.recv().await {
        if let CanonicalStreamEvent::TextDelta(chunk) = ev? {
            reply.push_str(&chunk);
        }
    }

    let tagged_reply = format!("[Degraded · Local model: {model_id}] {reply}");
    let existing_events = store.list_events(turn.session_id, 0, 10_000)?;
    let next_seq = existing_events.last().map_or(1, |e| e.seq + 1);
    store.append_event(EpisodicEventRecord {
        session_id: turn.session_id,
        seq: next_seq,
        timestamp_ms: now_ms(),
        kind: EpisodicEventKind::AssistantMessage {
            text: tagged_reply.clone(),
            reasoning_summary: Some("Local-model degraded continuation".into()),
            model_id: format!("ollama/{model_id}"),
        },
        token_estimate: u32::try_from(tagged_reply.len().div_ceil(4)).unwrap_or(1),
        git_ref: None,
        artifact_path: None,
    })?;

    let updated = queue.mark_continued_locally(queue_id, model_id, &tagged_reply)?;
    Ok((updated, tagged_reply))
}

/// Result of switching provider, account, or connection level mid-session (`REQ-023-02`, `AC-023-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidSessionSwitchReport {
    pub session_id: IdBytes,
    pub target_provider_id: String,
    pub target_level: ConnectionLevel,
    pub target_account_label: String,
    pub preserved_event_count: usize,
    pub preserved_tool_event_count: usize,
    pub preserved_checkpoint_count: usize,
    pub handoff: HandoffOutcome,
    /// Present whenever a lossy conversion occurred (`REQ-023-02` §8: original preserved alongside converted view).
    pub preserved_original_meta_key: Option<String>,
}

/// Switches level, account, or provider mid-session without rebuilding or mutating transcript,
/// tool history, or workspace checkpoints; marks & preserves originals on any lossy conversion (`AC-023-02`).
#[allow(clippy::too_many_arguments)]
pub fn switch_session_mid_flight(
    store: &AxionStore,
    session_id: IdBytes,
    target_provider_id: &str,
    target_level: ConnectionLevel,
    target_account_label: &str,
    target_caps: &ModelCapabilities,
    canonical_messages: &[CanonicalMessage],
) -> Result<MidSessionSwitchReport, ServiceError> {
    let events = store.list_events(session_id, 0, 100_000)?;
    let preserved_event_count = events.len();
    let preserved_tool_event_count = events
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                EpisodicEventKind::ToolInvocation { .. } | EpisodicEventKind::ToolResult { .. }
            )
        })
        .count();
    let preserved_checkpoint_count =
        WorkspaceCheckpointManager::list_checkpoint_ids(store, session_id)?.len();

    let handoff = adapt_messages_for_target(canonical_messages, target_provider_id, target_caps);
    let mut preserved_original_meta_key = None;

    if !handoff.conversions.is_empty() {
        // REQ-023-02 §8: preserve original verbatim alongside converted view and mark every lossy delta.
        let key = format!(
            "degradation:preserved_original:{}:{:x}",
            now_ms(),
            blake3::hash(&session_id).as_bytes()[0]
        );
        let original_json = serde_json::to_string(canonical_messages).map_err(|err| {
            ServiceError::Storage(axion_storage::StorageError::Codec(err.to_string()))
        })?;
        store.put_meta(&key, &original_json)?;
        preserved_original_meta_key = Some(key.clone());

        let next_seq = events.last().map_or(1, |e| e.seq + 1);
        let summary = handoff
            .conversions
            .iter()
            .map(|c| c.inline_marker.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        store.append_event(EpisodicEventRecord {
            session_id,
            seq: next_seq,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::SystemNotice {
                code: "LOSSY_HANDOFF_MARKED".into(),
                message: format!(
                    "Switched to {target_provider_id} ({} · {target_account_label}); original preserved at '{key}'. {summary}",
                    target_level.code()
                ),
            },
            token_estimate: 24,
            git_ref: None,
            artifact_path: None,
        })?;
    }

    Ok(MidSessionSwitchReport {
        session_id,
        target_provider_id: target_provider_id.to_string(),
        target_level,
        target_account_label: target_account_label.to_string(),
        preserved_event_count,
        preserved_tool_event_count,
        preserved_checkpoint_count,
        handoff,
        preserved_original_meta_key,
    })
}

/// Offline-queued action record persisted when a network tool is invoked while offline (`REQ-023-03` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedOfflineToolAction {
    pub action_id: String,
    pub session_id: IdBytes,
    pub tool_name: String,
    pub args_json: String,
    pub created_at_ms: i64,
}

/// Result of routing a tool invocation through offline-aware execution (`AC-023-03`, `NFR-023-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OfflineToolOutcome {
    ExecutedLocally(ToolDispatchOutcome),
    ExecutedLocalDocument {
        relative_path: String,
        bytes: usize,
        lines: usize,
        preview: String,
    },
    QueuedOffline {
        action_id: String,
        tool_name: String,
        offline_notice: String,
    },
}

/// Returns whether `family` is fully functional offline with zero network calls (`REQ-023-03`, `NFR-023-04`).
#[must_use]
pub const fn is_offline_capable_family(family: ToolFamily) -> bool {
    matches!(
        family,
        ToolFamily::Filesystem
            | ToolFamily::Search
            | ToolFamily::Shell
            | ToolFamily::Git
            | ToolFamily::Document
    )
}

/// Routes a tool invocation in `connectivity` mode:
/// - Offline-capable tools (`fs_*`, `search_workspace`, `git_*`, `shell_exec`, `document_read`) execute immediately with zero network calls (`NFR-023-04`).
/// - Network-requiring tools (`http_fetch`, remote MCP) when `Offline` are queued durably with an explicit offline notice (`REQ-023-03` §8).
#[allow(clippy::too_many_arguments)]
pub fn execute_offline_aware_tool(
    registry: &NativeToolRegistry,
    store: &AxionStore,
    policy: &PermissionPolicy,
    sandbox: &SandboxedExecutor,
    kill_switch: Option<&KillSwitchCoordinator>,
    session_id: IdBytes,
    connectivity: ConnectivityState,
    tool_call_id: &str,
    tool_name: &str,
    args: &serde_json::Value,
    bypass_approval: bool,
) -> Result<OfflineToolOutcome, ServiceError> {
    if tool_name == "document_read" {
        let rel = args
            .get("path")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                ServiceError::PermissionDenied("document_read requires 'path'".into())
            })?;
        let confined = sandbox.resolve_confined_path(store, Some(session_id), policy.tier, rel)?;
        let content = std::fs::read_to_string(&confined).map_err(|err| {
            ServiceError::SandboxBlocked(format!("offline document read failed: {err}"))
        })?;
        let lines = content.lines().count();
        let preview: String = content.chars().take(240).collect();
        return Ok(OfflineToolOutcome::ExecutedLocalDocument {
            relative_path: rel.to_string(),
            bytes: content.len(),
            lines,
            preview,
        });
    }

    let requires_network = registry
        .descriptors()
        .iter()
        .find(|d| d.name == tool_name)
        .map_or(
            tool_name == "http_fetch" || tool_name.starts_with("mcp_"),
            |d| !is_offline_capable_family(d.family),
        );

    if connectivity == ConnectivityState::Offline && requires_network {
        let mut queued = list_queued_offline_tool_actions(store)?;
        let ts = now_ms();
        let action_id = format!("offline-tool-{}-{ts}", queued.len() + 1);
        queued.push(QueuedOfflineToolAction {
            action_id: action_id.clone(),
            session_id,
            tool_name: tool_name.to_string(),
            args_json: redact_secrets(&args.to_string()),
            created_at_ms: ts,
        });
        let encoded = serde_json::to_string(&queued).map_err(|err| {
            ServiceError::Storage(axion_storage::StorageError::Codec(err.to_string()))
        })?;
        store.put_meta(OFFLINE_TOOL_QUEUE_META_KEY, &encoded)?;
        return Ok(OfflineToolOutcome::QueuedOffline {
            action_id,
            tool_name: tool_name.to_string(),
            offline_notice: format!(
                "Offline mode active: '{tool_name}' requires network access and has been queued for reconnect. Local file, document, git, and terminal tools remain fully functional."
            ),
        });
    }

    let args_json = args.to_string();
    let result = registry.dispatch(
        store,
        session_id,
        policy,
        sandbox,
        kill_switch,
        tool_call_id,
        tool_name,
        &args_json,
        bypass_approval,
    )?;
    Ok(OfflineToolOutcome::ExecutedLocally(result))
}

/// Lists all offline-queued network tool actions persisted in `store`.
pub fn list_queued_offline_tool_actions(
    store: &AxionStore,
) -> Result<Vec<QueuedOfflineToolAction>, ServiceError> {
    let Some(raw) = store.get_meta::<String>(OFFLINE_TOOL_QUEUE_META_KEY)? else {
        return Ok(Vec::new());
    };
    serde_json::from_str(&raw)
        .map_err(|err| ServiceError::Storage(axion_storage::StorageError::Codec(err.to_string())))
}

/// Probes remote connectivity health with a bounded timeout (`ConnectivityMonitor`).
pub async fn probe_connectivity(health_url: &str, timeout: Duration) -> ConnectivityState {
    let client = reqwest::Client::new();
    match tokio::time::timeout(timeout, client.get(health_url).send()).await {
        Ok(Ok(resp)) if resp.status().is_success() => ConnectivityState::Online,
        Ok(Ok(_)) => ConnectivityState::Degraded,
        Ok(Err(_)) | Err(_) => ConnectivityState::Offline,
    }
}

/// Visible degradation banner projected into `WorkbenchView.slint` (`NFR-023-03`, `ADR-0025`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DegradationBannerState {
    pub active: bool,
    pub connectivity: ConnectivityState,
    pub what_failed: String,
    pub what_runs_instead: String,
    pub queued_count: usize,
    pub can_continue_locally: bool,
    pub local_model_label: String,
    pub retry_available: bool,
    pub switch_back_available: bool,
}

impl DegradationBannerState {
    /// Builds a visible banner state from connectivity, failure cause, local offer, and queue count.
    #[must_use]
    pub fn build(
        connectivity: ConnectivityState,
        what_failed: &str,
        local_offer: &LocalContinuationOffer,
        queued_count: usize,
        continued_locally: bool,
    ) -> Self {
        let (can_continue_locally, local_model_label, what_runs_instead) = match local_offer {
            LocalContinuationOffer::Available {
                recommended_model, ..
            } => (
                true,
                recommended_model.clone(),
                if continued_locally {
                    format!(
                        "Running locally on Ollama ({recommended_model}); remote turn queued for reconnect."
                    )
                } else {
                    format!(
                        "Turn queued safely; local continuation ready via Ollama ({recommended_model}) and offline tools active."
                    )
                },
            ),
            LocalContinuationOffer::HardwareInsufficient { setup_guidance, .. }
            | LocalContinuationOffer::NotConfigured { setup_guidance, .. } => (
                false,
                String::new(),
                format!("Turn queued safely; offline local tools active. {setup_guidance}"),
            ),
        };
        let active =
            connectivity != ConnectivityState::Online || queued_count > 0 || continued_locally;
        Self {
            active,
            connectivity,
            what_failed: redact_secrets(what_failed),
            what_runs_instead,
            queued_count,
            can_continue_locally,
            local_model_label,
            retry_available: queued_count > 0,
            switch_back_available: continued_locally && connectivity == ConnectivityState::Online,
        }
    }
}

/// User notification emitted when connectivity returns and queued turns retry (`REQ-023-04`, `AC-023-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconnectResolutionNotice {
    pub connectivity: ConnectivityState,
    pub completed_queue_ids: Vec<String>,
    pub still_queued_ids: Vec<String>,
    pub diagnostics: Vec<AuthDiagnosticsReport>,
    pub user_notification: String,
}

/// Retries eligible queued turns when connectivity returns, respecting exponential backoff
/// (`NFR-023-02`), notifying the user of completed turns (`AC-023-04`), and preserving any failed
/// retry in the queue with 7-step diagnostics (`REQ-023-04` §8 — never drops a turn).
pub async fn retry_queued_turns_on_reconnect(
    store: &AxionStore,
    queue: &TurnQueue<'_>,
    gateway: &AiGateway,
    endpoint: &ProviderEndpoint,
    health_url: &str,
    now_timestamp_ms: i64,
    force_immediate: bool,
) -> Result<ReconnectResolutionNotice, ServiceError> {
    let conn = probe_connectivity(health_url, Duration::from_secs(2)).await;
    let active: Vec<QueuedTurn> = queue
        .list_all()?
        .into_iter()
        .filter(|t| {
            matches!(
                t.status,
                QueuedTurnStatus::Pending | QueuedTurnStatus::ContinuedLocally
            )
        })
        .collect();

    if conn == ConnectivityState::Offline {
        let still: Vec<String> = active.iter().map(|t| t.queue_id.clone()).collect();
        return Ok(ReconnectResolutionNotice {
            connectivity: conn,
            completed_queue_ids: vec![],
            still_queued_ids: still.clone(),
            diagnostics: vec![],
            user_notification: format!(
                "Still offline; {} queued turn(s) preserved for automatic retry when connectivity returns.",
                still.len()
            ),
        });
    }

    let mut completed_ids = Vec::new();
    let mut still_ids = Vec::new();
    let mut diagnostics = Vec::new();

    for turn in active {
        if !force_immediate && now_timestamp_ms < turn.next_retry_after_ms {
            still_ids.push(turn.queue_id);
            continue;
        }

        let req = CanonicalRequest {
            provider_id: endpoint.provider_id.clone(),
            model_id: turn.model_id.clone(),
            system_prompt: None,
            system_cache_control: false,
            previous_response_id: None,
            messages: vec![CanonicalMessage {
                role: MessageRole::User,
                parts: vec![ContentPart::Text {
                    text: turn.prompt_text.clone(),
                }],
                cache_breakpoint: false,
            }],
            tools: vec![],
            reasoning_effort: ReasoningEffort::Off,
            reasoning_budget_tokens: None,
            max_output_tokens: Some(256),
            temperature: None,
            stream: true,
            background: false,
        };

        let (tx, mut rx) = mpsc::channel(64);
        match gateway.stream_request(endpoint, &req, tx).await {
            Ok(()) => {
                let mut reply = String::new();
                let mut stream_err = None;
                while let Some(ev) = rx.recv().await {
                    match ev {
                        Ok(CanonicalStreamEvent::TextDelta(t)) => reply.push_str(&t),
                        Ok(_) => {}
                        Err(err) => {
                            stream_err = Some(err);
                            break;
                        }
                    }
                }
                if let Some(err) = stream_err {
                    let _ = queue.record_retry_failure(
                        &turn.queue_id,
                        &err.to_string(),
                        now_timestamp_ms,
                    )?;
                    still_ids.push(turn.queue_id);
                    diagnostics.push(run_auth_diagnostics(&AuthDiagnosticInput {
                        provider_id: endpoint.provider_id.clone(),
                        level: ConnectionLevel::L1OfficialApiKey,
                        token_present: true,
                        token_expired: matches!(err, axion_providers::ProviderError::Auth(_)),
                        endpoint_reachable: true,
                        fingerprint_valid: true,
                        quota_available: !matches!(
                            err,
                            axion_providers::ProviderError::SpendCap(_)
                        ),
                        provider_status_ok: false,
                        bot_challenge_detected: false,
                        offline: false,
                    }));
                } else {
                    let events = store.list_events(turn.session_id, 0, 100_000)?;
                    let next_seq = events.last().map_or(1, |e| e.seq + 1);
                    store.append_event(EpisodicEventRecord {
                        session_id: turn.session_id,
                        seq: next_seq,
                        timestamp_ms: now_timestamp_ms,
                        kind: EpisodicEventKind::AssistantMessage {
                            text: reply.clone(),
                            reasoning_summary: None,
                            model_id: turn.model_id.clone(),
                        },
                        token_estimate: u32::try_from(reply.len().div_ceil(4)).unwrap_or(1),
                        git_ref: None,
                        artifact_path: None,
                    })?;
                    let _ = queue.mark_completed(&turn.queue_id, &reply)?;
                    completed_ids.push(turn.queue_id);
                }
            }
            Err(err) => {
                // REQ-023-04 §8: keep queue, attach diagnostics, never drop turn!
                let is_auth = matches!(err, axion_providers::ProviderError::Auth(_));
                let _ = queue.record_retry_failure(
                    &turn.queue_id,
                    &err.to_string(),
                    now_timestamp_ms,
                )?;
                still_ids.push(turn.queue_id);
                diagnostics.push(run_auth_diagnostics(&AuthDiagnosticInput {
                    provider_id: endpoint.provider_id.clone(),
                    level: ConnectionLevel::L1OfficialApiKey,
                    token_present: true,
                    token_expired: is_auth,
                    endpoint_reachable: !matches!(err, axion_providers::ProviderError::Network(_)),
                    fingerprint_valid: true,
                    quota_available: !matches!(err, axion_providers::ProviderError::SpendCap(_)),
                    provider_status_ok: !matches!(
                        err,
                        axion_providers::ProviderError::Overloaded(_)
                    ),
                    bot_challenge_detected: false,
                    offline: false,
                }));
            }
        }
    }

    let user_notification = if !completed_ids.is_empty() && still_ids.is_empty() {
        format!(
            "Connectivity restored: {} queued turn(s) completed automatically.",
            completed_ids.len()
        )
    } else if !completed_ids.is_empty() {
        format!(
            "Connectivity restored: {} queued turn(s) completed; {} turn(s) remain queued with exponential backoff.",
            completed_ids.len(),
            still_ids.len()
        )
    } else {
        format!(
            "Retry deferred/failed for {} queued turn(s); turns preserved safely with diagnostics.",
            still_ids.len()
        )
    };

    Ok(ReconnectResolutionNotice {
        connectivity: conn,
        completed_queue_ids: completed_ids,
        still_queued_ids: still_ids,
        diagnostics,
        user_notification,
    })
}
