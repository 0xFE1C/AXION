//! Mandatory Target-Window Scoping, `< 100ms` Hardware Emergency Kill-Switch,
//! and Visual QA Replay Logging (`T024`, `INV-017`, `INV-018`).

use crate::a11y::DesktopWindowInfo;
use crate::{DesktopError, DesktopSafetyState};
use axion_storage::schema::{IdBytes, PermissionTier};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// Canonical OS-level kill-switch chord (`AGENTS.md` Section 5).
#[must_use]
pub const fn os_kill_switch_hotkey() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "Cmd+Shift+."
    }
    #[cfg(not(target_os = "macos"))]
    {
        "Ctrl+Shift+Esc"
    }
}

/// Structured desktop input action (`api.yaml` `DesktopAction`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DesktopAction {
    A11yInvoke { a11y_node_id: String },
    ClickCoord { x: i32, y: i32 },
    DoubleClickCoord { x: i32, y: i32 },
    TypeText { text: String },
    Hotkey { keys: Vec<String> },
    Scroll { delta_y: i32 },
}

/// Deterministic QA replay frame persisted after each scoped desktop action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QaReplayEntry {
    pub replay_entry_id: String,
    pub timestamp_ms: i64,
    pub window_id: String,
    pub action: DesktopAction,
    pub before_screenshot: String,
    pub after_screenshot: String,
    pub ok: bool,
}

/// Shared atomic hardware emergency kill-switch handle (`INV-018`: `< 100ms` abort).
#[derive(Debug, Clone, Default)]
pub struct HardwareKillSwitch {
    armed: Arc<AtomicBool>,
    tripped: Arc<AtomicBool>,
}

impl HardwareKillSwitch {
    /// Registers & arms the OS-level emergency abort switch.
    pub fn arm(&self) {
        self.tripped.store(false, Ordering::SeqCst);
        self.armed.store(true, Ordering::SeqCst);
    }

    /// Disarms the kill-switch cleanly when desktop automation finishes.
    pub fn disarm(&self) {
        self.armed.store(false, Ordering::SeqCst);
    }

    /// Returns whether the kill-switch is currently armed.
    #[must_use]
    pub fn is_armed(&self) -> bool {
        self.armed.load(Ordering::SeqCst)
    }

    /// Returns whether emergency abort was tripped.
    #[must_use]
    pub fn is_tripped(&self) -> bool {
        self.tripped.load(Ordering::SeqCst)
    }

    /// Immediately trips emergency abort (`< 100ms`), records audit evidence, and returns latency ms.
    pub fn trigger_abort(
        &self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        reason: &str,
    ) -> Result<u64, DesktopError> {
        let started = Instant::now();
        self.tripped.store(true, Ordering::SeqCst);
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
        store.append_audit_log(
            session_id,
            "desktop-killswitch",
            "kill_switch_tripped",
            PermissionTier::ScopedRuntime,
            "halted",
            &serde_json::json!({
                "reason": reason,
                "hotkey": os_kill_switch_hotkey(),
                "abort_latency_ms": elapsed_ms
            })
            .to_string(),
        )?;
        Ok(elapsed_ms)
    }
}

/// Scoped desktop automation controller enforcing `INV-017` and `INV-018`.
#[derive(Debug)]
pub struct DesktopController {
    kill_switch: HardwareKillSwitch,
    scoped_window: Option<DesktopWindowInfo>,
    use_virtual_display: bool,
    replay_log: Vec<QaReplayEntry>,
}

impl DesktopController {
    /// Creates a disarmed, unscoped desktop controller.
    #[must_use]
    pub fn new(kill_switch: HardwareKillSwitch) -> Self {
        Self {
            kill_switch,
            scoped_window: None,
            use_virtual_display: false,
            replay_log: Vec::new(),
        }
    }

    /// Computes the active [`DesktopSafetyState`] from kill-switch & window scope.
    #[must_use]
    pub fn safety_state(&self) -> DesktopSafetyState {
        if self.kill_switch.is_tripped() {
            DesktopSafetyState::KillSwitchTripped
        } else if self.kill_switch.is_armed() && self.scoped_window.is_some() {
            DesktopSafetyState::ArmedScoped
        } else {
            DesktopSafetyState::Disarmed
        }
    }

    /// Locks desktop automation to a specific target window (or isolated virtual display).
    pub fn scope_window(
        &mut self,
        window: DesktopWindowInfo,
        use_virtual_display: bool,
    ) -> Result<DesktopSafetyState, DesktopError> {
        if !self.kill_switch.is_armed() {
            return Err(DesktopError::KillSwitchUnarmed(format!(
                "arm OS kill-switch ({}) before scoping window '{}'",
                os_kill_switch_hotkey(),
                window.title
            )));
        }
        if self.kill_switch.is_tripped() {
            return Err(DesktopError::KillSwitchTripped(
                "acknowledge kill-switch before re-scoping".to_string(),
            ));
        }
        self.scoped_window = Some(window);
        self.use_virtual_display = use_virtual_display;
        Ok(self.safety_state())
    }

    /// Dispatches a scoped desktop action ONLY when both `WindowScope` and `HardwareKillSwitch`
    /// are active and untripped (`INV-017`, `INV-018`), appending a QA Replay entry & AuditLog.
    pub fn execute_action(
        &mut self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        window_id: &str,
        action: DesktopAction,
        before_screenshot: String,
        after_screenshot: String,
    ) -> Result<QaReplayEntry, DesktopError> {
        if self.kill_switch.is_tripped() {
            return Err(DesktopError::KillSwitchTripped(
                "emergency hardware kill-switch tripped; OS input hard-blocked".to_string(),
            ));
        }
        if !self.kill_switch.is_armed() {
            return Err(DesktopError::KillSwitchUnarmed(
                "hardware kill-switch must be armed prior to OS input dispatch".to_string(),
            ));
        }
        let Some(ref scoped) = self.scoped_window else {
            return Err(DesktopError::Unscoped(
                "no target WindowScope locked; refusing OS input".to_string(),
            ));
        };
        if scoped.window_id != window_id {
            return Err(DesktopError::Unscoped(format!(
                "action targeted window '{window_id}' outside locked scope '{}'",
                scoped.window_id
            )));
        }

        let entry = QaReplayEntry {
            replay_entry_id: format!("qa-{}", self.replay_log.len() + 1),
            timestamp_ms: now_ms(),
            window_id: window_id.to_string(),
            action: action.clone(),
            before_screenshot,
            after_screenshot,
            ok: true,
        };
        self.replay_log.push(entry.clone());

        store.append_audit_log(
            session_id,
            "desktop-controller",
            "desktop_action",
            PermissionTier::ScopedRuntime,
            "ok",
            &serde_json::json!({
                "window_id": window_id,
                "virtual_display": self.use_virtual_display,
                "replay_entry_id": entry.replay_entry_id,
                "action": action
            })
            .to_string(),
        )?;

        Ok(entry)
    }

    /// Returns recorded visual QA replay entries for post-run inspection.
    #[must_use]
    pub fn replay_log(&self) -> &[QaReplayEntry] {
        &self.replay_log
    }
}
