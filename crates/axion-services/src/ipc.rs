//! Storage-backed session & HITL approval service helpers paired with pure `axion_core::ipc`.

use crate::ServiceError;
pub use axion_core::ipc::{UI_COMMAND_CHANNEL_CAPACITY, UiCommand, resolve_shortcut_command};
use axion_storage::schema::{
    ApprovalStatus, ExecutionMode, IdBytes, PermissionTier, ReasoningEffort, SessionRecord,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};

/// Session & HITL approval helper used by Home, Workbench, and Mission Control views.
pub struct SessionService;

impl SessionService {
    /// Creates and persists a fresh continuous zero-reset session in `TABLE_SESSIONS`.
    pub fn create_session(
        store: &AxionStore,
        workspace_id: Option<IdBytes>,
        title: &str,
        execution_mode: ExecutionMode,
        permission_tier: PermissionTier,
        provider_id: &str,
        model_id: &str,
    ) -> Result<SessionRecord, ServiceError> {
        let now = now_ms();
        let rec = SessionRecord {
            session_id: next_ulid_bytes(),
            workspace_id,
            title: title.to_string(),
            execution_mode,
            permission_tier,
            active_provider_id: provider_id.to_string(),
            active_model_id: model_id.to_string(),
            reasoning_effort: ReasoningEffort::High,
            l1_tokens_used: 0,
            l1_tokens_budget: 200_000,
            compaction_generation: 0,
            last_event_seq: 0,
            unread: false,
            archived: false,
            created_at_ms: now,
            updated_at_ms: now,
        };
        store.upsert_session(&rec)?;
        Ok(rec)
    }

    /// Resolves a pending HITL approval in `TABLE_APPROVAL_QUEUE` and writes an audit record.
    pub fn decide_approval(
        store: &AxionStore,
        approval_id: IdBytes,
        decision: ApprovalStatus,
    ) -> Result<bool, ServiceError> {
        let approvals = store.list_approvals()?;
        let Some(mut target) = approvals.into_iter().find(|a| a.approval_id == approval_id) else {
            return Ok(false);
        };

        target.status = decision;
        target.resolved_at_ms = Some(now_ms());
        store.upsert_approval(&target)?;
        store.append_audit_log(
            Some(target.session_id),
            "user",
            "hitl_approval_decision",
            target.required_tier,
            &format!("{decision:?}"),
            &format!("{{\"title\":\"{}\"}}", target.title),
        )?;
        Ok(true)
    }
}
