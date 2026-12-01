//! Canonical Rust Core <-> Slint UI IPC commands, events, and keyboard shortcut mapping
//! (`api.yaml` Section A, `04-uiux.md` Section 4).

use crate::{AppRoute, CoreError};
use axion_storage::schema::{
    ApprovalStatus, ExecutionMode, IdBytes, PermissionTier, ReasoningEffort, SessionRecord,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use serde::{Deserialize, Serialize};

/// Bounded command channel capacity from Slint UI -> `axion-core` (`api.yaml` Section A).
pub const UI_COMMAND_CHANNEL_CAPACITY: usize = 256;

/// Commands dispatched asynchronously from Slint UI callbacks into `axion-core`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiCommand {
    SessionCreate {
        workspace_id: Option<IdBytes>,
        execution_mode: ExecutionMode,
        permission_tier: PermissionTier,
    },
    SessionSelect {
        session_id: IdBytes,
    },
    ComposerSubmit {
        session_id: IdBytes,
        prompt_text: String,
        execution_mode: ExecutionMode,
        permission_tier: PermissionTier,
        provider_id: String,
        model_id: String,
        reasoning_effort: ReasoningEffort,
    },
    ComposerCancelTurn {
        session_id: IdBytes,
    },
    ToggleSidebar,
    ToggleRightPane,
    OpenCommandPalette,
    NavigateRoute(AppRoute),
    ToggleBrowserPicker {
        session_id: IdBytes,
        enabled: bool,
    },
    ForceCompaction {
        session_id: IdBytes,
    },
    ApprovalDecide {
        approval_id: IdBytes,
        decision: ApprovalStatus,
    },
    HardwareKillSwitchTriggered,
}

/// Maps normalized keyboard shortcut tokens (`"Ctrl+N"`, `"Ctrl+K"`, `"Ctrl+B"`, `"Ctrl+,"`,
/// `"Ctrl+Shift+M"`, `"Ctrl+Shift+Esc"`, etc.) into canonical [`UiCommand`]s (`04-uiux.md` Section 4).
#[must_use]
pub fn resolve_shortcut_command(
    shortcut: &str,
    active_session: Option<IdBytes>,
    default_mode: ExecutionMode,
    default_tier: PermissionTier,
) -> Option<UiCommand> {
    match shortcut.trim() {
        "Ctrl+Shift+Esc" | "Cmd+Shift+." => Some(UiCommand::HardwareKillSwitchTriggered),
        "Ctrl+N" | "Cmd+N" => Some(UiCommand::SessionCreate {
            workspace_id: None,
            execution_mode: default_mode,
            permission_tier: default_tier,
        }),
        "Ctrl+K" | "Cmd+K" => Some(UiCommand::OpenCommandPalette),
        "Ctrl+B" | "Cmd+B" => Some(UiCommand::ToggleSidebar),
        "Ctrl+\\" | "Cmd+\\" => Some(UiCommand::ToggleRightPane),
        "Ctrl+Shift+M" | "Cmd+Shift+M" => Some(UiCommand::NavigateRoute(AppRoute::MissionControl)),
        "Ctrl+," | "Cmd+," => Some(UiCommand::NavigateRoute(AppRoute::Settings)),
        "Ctrl+Shift+C" | "Cmd+Shift+C" => {
            active_session.map(|session_id| UiCommand::ForceCompaction { session_id })
        }
        "Ctrl+Shift+P" | "Cmd+Shift+P" => {
            active_session.map(|session_id| UiCommand::ToggleBrowserPicker {
                session_id,
                enabled: true,
            })
        }
        _ => None,
    }
}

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
    ) -> Result<SessionRecord, CoreError> {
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
    ) -> Result<bool, CoreError> {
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
