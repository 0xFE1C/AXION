//! Canonical Rust Core <-> Slint UI IPC commands and keyboard shortcut mapping
//! (`api.yaml` Section A, `04-uiux.md` Section 4).

use crate::{AppRoute, ApprovalStatus, ExecutionMode, IdBytes, PermissionTier, ReasoningEffort};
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
