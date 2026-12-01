//! Mandatory Target-Window Scoping, Real OS Process-Tree Emergency Kill-Switch,
//! and Visual QA Replay Logging (`Feature 008`, `REQ-008-04`, `AC-008-04`, `AC-008-06`,
//! `ADR-0009`, resolves GitHub Issue `#6`).

use crate::a11y::DesktopWindowInfo;
use crate::{DesktopError, DesktopSafetyState};
use axion_core::permissions::redact_secrets;
use axion_storage::schema::{IdBytes, PermissionTier};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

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

/// Registered OS process tracked by [`HardwareKillSwitch`] for process-tree termination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackedOsProcess {
    pub label: String,
    pub pid: u32,
}

/// Measured result of terminating one OS process tree (`REQ-008-04`, `AC-008-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessTreeKillOutcome {
    pub label: String,
    pub root_pid: u32,
    pub terminated_pids: Vec<u32>,
    pub escalated_force_kill: bool,
    pub remaining_alive_pids: Vec<u32>,
    pub elapsed_ms: u64,
}

/// Structured report emitted when [`HardwareKillSwitch::trigger_abort_with_report`] runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopAbortReport {
    pub elapsed_ms: u64,
    pub hotkey: String,
    pub process_outcomes: Vec<ProcessTreeKillOutcome>,
}

/// Shared atomic hardware emergency kill-switch handle with real OS process-tree termination.
#[derive(Debug, Clone, Default)]
pub struct HardwareKillSwitch {
    armed: Arc<AtomicBool>,
    tripped: Arc<AtomicBool>,
    tracked_processes: Arc<Mutex<Vec<TrackedOsProcess>>>,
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

    /// Registers a live OS child process PID so emergency abort terminates its entire tree.
    pub fn register_process(&self, label: impl Into<String>, pid: u32) {
        if pid == 0 {
            return;
        }
        let mut guard = self
            .tracked_processes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !guard.iter().any(|p| p.pid == pid) {
            guard.push(TrackedOsProcess {
                label: label.into(),
                pid,
            });
        }
    }

    /// Unregisters a completed OS child process PID.
    pub fn unregister_process(&self, pid: u32) {
        let mut guard = self
            .tracked_processes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.retain(|p| p.pid != pid);
    }

    /// Immediately trips emergency abort, terminates every tracked OS child process tree
    /// (escalating from graceful `TERM` to forced `KILL` / `taskkill /T /F` within `<= 1 s`),
    /// records a secret-redacted audit entry, and returns the measured latency in milliseconds.
    pub fn trigger_abort(
        &self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        reason: &str,
    ) -> Result<u64, DesktopError> {
        let report = self.trigger_abort_with_report(store, session_id, reason)?;
        Ok(report.elapsed_ms)
    }

    /// Trips emergency abort and returns the full [`DesktopAbortReport`] with per-tree outcomes.
    pub fn trigger_abort_with_report(
        &self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        reason: &str,
    ) -> Result<DesktopAbortReport, DesktopError> {
        let started = Instant::now();
        self.tripped.store(true, Ordering::SeqCst);

        let tracked: Vec<TrackedOsProcess> = {
            let mut guard = self
                .tracked_processes
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *guard)
        };

        let mut process_outcomes = Vec::with_capacity(tracked.len());
        for proc_entry in tracked {
            let outcome = terminate_process_tree(&proc_entry.label, proc_entry.pid, 120);
            process_outcomes.push(outcome);
        }

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
        let safe_reason = redact_secrets(reason);

        store.append_audit_log(
            session_id,
            "desktop-killswitch",
            "kill_switch_tripped",
            PermissionTier::ScopedRuntime,
            "halted",
            &serde_json::json!({
                "reason": safe_reason,
                "hotkey": os_kill_switch_hotkey(),
                "abort_latency_ms": elapsed_ms,
                "process_outcomes": process_outcomes
            })
            .to_string(),
        )?;

        Ok(DesktopAbortReport {
            elapsed_ms,
            hotkey: os_kill_switch_hotkey().to_string(),
            process_outcomes,
        })
    }
}

/// Terminates an OS process and all of its descendants in 100% safe Rust (`unsafe_code = "deny"`).
///
/// Sends graceful termination first on Unix (`SIGTERM`), polls up to `grace_ms`, and if any
/// process ignores termination (`REQ-008-04` §8), escalates immediately to forced termination
/// (`SIGKILL` on Unix; `taskkill /PID <pid> /T /F` on Windows).
#[must_use]
pub fn terminate_process_tree(label: &str, root_pid: u32, grace_ms: u64) -> ProcessTreeKillOutcome {
    let started = Instant::now();
    if root_pid == 0 || root_pid == std::process::id() {
        return ProcessTreeKillOutcome {
            label: label.to_string(),
            root_pid,
            terminated_pids: Vec::new(),
            escalated_force_kill: false,
            remaining_alive_pids: Vec::new(),
            elapsed_ms: 0,
        };
    }

    #[cfg(unix)]
    {
        let mut all_pids = collect_unix_process_tree(root_pid);
        all_pids.insert(root_pid);
        // Never kill our own process.
        all_pids.remove(&std::process::id());

        // Phase 1: Graceful SIGTERM to children first, then root.
        let ordered: Vec<u32> = all_pids.iter().copied().collect();
        send_unix_signal(&ordered, "-TERM");

        // Poll briefly for graceful exit.
        let deadline = Instant::now() + Duration::from_millis(grace_ms.min(250));
        loop {
            let mut refreshed = collect_unix_process_tree(root_pid);
            refreshed.insert(root_pid);
            refreshed.remove(&std::process::id());
            all_pids.extend(refreshed.iter().copied());

            let alive: Vec<u32> = all_pids
                .iter()
                .copied()
                .filter(|&pid| is_pid_alive(pid))
                .collect();
            if alive.is_empty() || Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }

        // Phase 2: Forced SIGKILL escalation if any member ignored SIGTERM (`REQ-008-04` §8).
        let still_alive_after_term: Vec<u32> = all_pids
            .iter()
            .copied()
            .filter(|&pid| is_pid_alive(pid))
            .collect();
        let escalated_force_kill = !still_alive_after_term.is_empty();
        if escalated_force_kill {
            // Re-scan once to catch newly forked grandchildren before SIGKILL.
            for pid in collect_unix_process_tree(root_pid) {
                if pid != std::process::id() {
                    all_pids.insert(pid);
                }
            }
            let kill_list: Vec<u32> = all_pids.iter().copied().collect();
            send_unix_signal(&kill_list, "-KILL");

            // Give the kernel a short window to transition processes out of runnable state.
            let kill_deadline = Instant::now() + Duration::from_millis(200);
            while Instant::now() < kill_deadline {
                if all_pids.iter().all(|&pid| !is_pid_alive(pid)) {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }

        let remaining_alive_pids: Vec<u32> = all_pids
            .iter()
            .copied()
            .filter(|&pid| is_pid_alive(pid))
            .collect();
        let terminated_pids: Vec<u32> = all_pids
            .iter()
            .copied()
            .filter(|pid| !remaining_alive_pids.contains(pid))
            .collect();

        ProcessTreeKillOutcome {
            label: label.to_string(),
            root_pid,
            terminated_pids,
            escalated_force_kill,
            remaining_alive_pids,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
        }
    }

    #[cfg(windows)]
    {
        let _ = grace_ms;
        // Phase 1: Try graceful tree stop (`/T` without `/F`), then escalate to `/T /F`.
        let graceful = Command::new("taskkill")
            .args(["/PID", &root_pid.to_string(), "/T"])
            .output();
        let graceful_ok = graceful.as_ref().is_ok_and(|o| o.status.success());

        let mut escalated_force_kill = false;
        if !graceful_ok || is_pid_alive(root_pid) {
            escalated_force_kill = true;
            let _ = Command::new("taskkill")
                .args(["/PID", &root_pid.to_string(), "/T", "/F"])
                .output();
            let kill_deadline = Instant::now() + Duration::from_millis(250);
            while Instant::now() < kill_deadline && is_pid_alive(root_pid) {
                thread::sleep(Duration::from_millis(15));
            }
        }

        let alive = is_pid_alive(root_pid);
        ProcessTreeKillOutcome {
            label: label.to_string(),
            root_pid,
            terminated_pids: if alive { Vec::new() } else { vec![root_pid] },
            escalated_force_kill,
            remaining_alive_pids: if alive { vec![root_pid] } else { Vec::new() },
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
        }
    }
}

/// Checks whether an OS process `pid` is currently alive and non-zombie.
#[must_use]
pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }

    #[cfg(target_os = "linux")]
    {
        let stat_path = format!("/proc/{pid}/stat");
        let Ok(content) = std::fs::read_to_string(stat_path) else {
            return false;
        };
        // Format: `<pid> (<comm>) <state> <ppid> ...`; zombie (`Z`) or dead (`X`) counts as terminated.
        if let Some(rparen) = content.rfind(')') {
            let rest = content[rparen + 1..].trim_start();
            if let Some(state) = rest.chars().next() {
                return !matches!(state, 'Z' | 'X' | 'x');
            }
        }
        true
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let Ok(out) = Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let stat = String::from_utf8_lossy(&out.stdout).trim().to_string();
        !stat.is_empty() && !stat.starts_with('Z')
    }

    #[cfg(windows)]
    {
        let filter = format!("PID eq {pid}");
        let Ok(out) = Command::new("tasklist")
            .args(["/FI", &filter, "/NH", "/FO", "CSV"])
            .output()
        else {
            return false;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        text.contains(&format!("\"{pid}\""))
    }
}

#[cfg(unix)]
fn send_unix_signal(pids: &[u32], signal: &str) {
    if pids.is_empty() {
        return;
    }
    let mut cmd = Command::new("kill");
    cmd.arg(signal);
    for pid in pids {
        cmd.arg(pid.to_string());
    }
    let _ = cmd.output();
}

#[cfg(target_os = "linux")]
fn collect_unix_process_tree(root_pid: u32) -> BTreeSet<u32> {
    let mut children_by_ppid: std::collections::HashMap<u32, Vec<u32>> =
        std::collections::HashMap::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            let Ok(pid) = name_str.parse::<u32>() else {
                continue;
            };
            let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            if let Some(rparen) = stat.rfind(')') {
                let mut fields = stat[rparen + 1..].split_whitespace();
                let _state = fields.next();
                if let Some(ppid_str) = fields.next()
                    && let Ok(ppid) = ppid_str.parse::<u32>()
                {
                    children_by_ppid.entry(ppid).or_default().push(pid);
                }
            }
        }
    }

    let mut visited = BTreeSet::new();
    let mut stack = vec![root_pid];
    while let Some(curr) = stack.pop() {
        if let Some(kids) = children_by_ppid.get(&curr) {
            for &kid in kids {
                if visited.insert(kid) {
                    stack.push(kid);
                }
            }
        }
    }
    visited
}

#[cfg(all(unix, not(target_os = "linux")))]
fn collect_unix_process_tree(root_pid: u32) -> BTreeSet<u32> {
    let mut children_by_ppid: std::collections::HashMap<u32, Vec<u32>> =
        std::collections::HashMap::new();
    if let Ok(out) = Command::new("ps").args(["-eo", "pid=,ppid="]).output() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines() {
            let mut parts = line.split_whitespace();
            if let (Some(pid_s), Some(ppid_s)) = (parts.next(), parts.next())
                && let (Ok(pid), Ok(ppid)) = (pid_s.parse::<u32>(), ppid_s.parse::<u32>())
            {
                children_by_ppid.entry(ppid).or_default().push(pid);
            }
        }
    }

    let mut visited = BTreeSet::new();
    let mut stack = vec![root_pid];
    while let Some(curr) = stack.pop() {
        if let Some(kids) = children_by_ppid.get(&curr) {
            for &kid in kids {
                if visited.insert(kid) {
                    stack.push(kid);
                }
            }
        }
    }
    visited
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
