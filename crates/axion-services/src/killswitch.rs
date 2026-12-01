//! Global Emergency Kill Switch Coordinator (`Feature 008`, `REQ-008-04`, `AC-008-04`,
//! `AC-008-06`, `NFR-008-01`..`03`, `ADR-0009`).
//!
//! Coordinates immediate (`<= 1 s`) cancellation across all active agents, native tools,
//! emulators, browser sessions, and OS child process trees, escalating from graceful
//! termination to forced termination when a process ignores signals (`REQ-008-04` §8).

use crate::ServiceError;
use axion_core::permissions::redact_secrets;
use axion_runtime_desktop::safety::{
    HardwareKillSwitch, ProcessTreeKillOutcome, os_kill_switch_hotkey, terminate_process_tree,
};
use axion_storage::AxionStore;
use axion_storage::schema::{IdBytes, PermissionTier};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::Notify;

/// Active subsystem category tracked by [`KillSwitchCoordinator`] (`AC-008-04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubsystemKind {
    Agent,
    Tool,
    Emulator,
    Browser,
}

/// Instant cancellation signal shared with async agent turns and tool loops.
#[derive(Debug, Clone, Default)]
pub struct CancellationSignal {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl CancellationSignal {
    /// Returns `true` if cancellation has been triggered.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Triggers cancellation and wakes all async waiters immediately.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    /// Awaits until cancellation is triggered.
    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        let notified = self.notify.notified();
        if self.is_cancelled() {
            return;
        }
        notified.await;
    }
}

struct TrackedHandle {
    id: String,
    label: String,
    kind: SubsystemKind,
    signal: CancellationSignal,
    stop_callback: Option<Box<dyn Fn() + Send + Sync>>,
}

#[derive(Debug, Clone)]
struct TrackedChildProcess {
    id: String,
    label: String,
    kind: SubsystemKind,
    pid: u32,
}

/// Structured stop report returned by [`KillSwitchCoordinator::trigger`] (`AC-008-04`, `AC-008-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KillSwitchReport {
    pub elapsed_ms: u64,
    pub hotkey: String,
    pub stopped_agents: Vec<String>,
    pub stopped_tools: Vec<String>,
    pub stopped_emulators: Vec<String>,
    pub stopped_browsers: Vec<String>,
    pub terminated_pids: Vec<u32>,
    pub forced_escalations: Vec<u32>,
    pub remaining_alive_pids: Vec<u32>,
    pub process_outcomes: Vec<ProcessTreeKillOutcome>,
    pub summary: String,
}

/// Unified kill-switch coordinator backed by [`HardwareKillSwitch`] and real OS tree kills.
#[derive(Clone, Default)]
pub struct KillSwitchCoordinator {
    hardware: HardwareKillSwitch,
    handles: Arc<Mutex<Vec<TrackedHandle>>>,
    processes: Arc<Mutex<Vec<TrackedChildProcess>>>,
}

impl std::fmt::Debug for KillSwitchCoordinator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KillSwitchCoordinator")
            .field("armed", &self.hardware.is_armed())
            .field("tripped", &self.hardware.is_tripped())
            .finish_non_exhaustive()
    }
}

impl KillSwitchCoordinator {
    /// Creates a coordinator backed by an existing [`HardwareKillSwitch`].
    #[must_use]
    pub fn with_hardware(hardware: HardwareKillSwitch) -> Self {
        Self {
            hardware,
            handles: Arc::new(Mutex::new(Vec::new())),
            processes: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Returns the underlying [`HardwareKillSwitch`].
    #[must_use]
    pub fn hardware(&self) -> &HardwareKillSwitch {
        &self.hardware
    }

    /// Arms and resets the kill switch for active work.
    pub fn arm(&self) {
        self.hardware.arm();
    }

    /// Returns whether the kill switch has been tripped.
    #[must_use]
    pub fn is_tripped(&self) -> bool {
        self.hardware.is_tripped()
    }

    /// Registers a cancellable subsystem handle (agent turn, tool, emulator, or browser session).
    pub fn register_subsystem(
        &self,
        kind: SubsystemKind,
        id: impl Into<String>,
        label: impl Into<String>,
        stop_callback: Option<Box<dyn Fn() + Send + Sync>>,
    ) -> CancellationSignal {
        let signal = CancellationSignal::default();
        if self.hardware.is_tripped() {
            signal.cancel();
            if let Some(cb) = stop_callback {
                cb();
            }
            return signal;
        }
        let mut guard = self
            .handles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.push(TrackedHandle {
            id: id.into(),
            label: label.into(),
            kind,
            signal: signal.clone(),
            stop_callback,
        });
        signal
    }

    /// Unregisters a completed subsystem handle by `id`.
    pub fn unregister_subsystem(&self, id: &str) {
        let mut guard = self
            .handles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.retain(|h| h.id != id);
    }

    /// Registers a live OS child process PID for process-tree termination on emergency stop.
    pub fn register_process(
        &self,
        kind: SubsystemKind,
        id: impl Into<String>,
        label: impl Into<String>,
        pid: u32,
    ) {
        if pid == 0 {
            return;
        }
        let label_str = label.into();
        let id_str = id.into();
        self.hardware.register_process(label_str.clone(), pid);
        let mut guard = self
            .processes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !guard.iter().any(|p| p.pid == pid) {
            guard.push(TrackedChildProcess {
                id: id_str,
                label: label_str,
                kind,
                pid,
            });
        }
    }

    /// Unregisters a completed OS child process PID.
    pub fn unregister_process(&self, pid: u32) {
        self.hardware.unregister_process(pid);
        let mut guard = self
            .processes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.retain(|p| p.pid != pid);
    }

    /// Fires the global emergency kill switch (`REQ-008-04`, `AC-008-04`, `AC-008-06`, `NFR-008-01`).
    ///
    /// Stops all tracked agents, tools, emulators, browser sessions, and OS child process trees
    /// within `<= 1 s`, escalating to forced kill when a process ignores termination, and writes
    /// a secret-redacted entry to the append-only `redb` audit log (`NFR-008-02`, `NFR-008-03`).
    pub fn trigger(
        &self,
        store: &AxionStore,
        session_id: Option<IdBytes>,
        reason: &str,
    ) -> Result<KillSwitchReport, ServiceError> {
        let started = Instant::now();

        let mut stopped_agents = Vec::new();
        let mut stopped_tools = Vec::new();
        let mut stopped_emulators = Vec::new();
        let mut stopped_browsers = Vec::new();

        // 1. Signal all in-process subsystems immediately.
        let handles: Vec<TrackedHandle> = {
            let mut guard = self
                .handles
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *guard)
        };
        for handle in handles {
            handle.signal.cancel();
            if let Some(cb) = handle.stop_callback {
                cb();
            }
            push_label(
                handle.kind,
                format!("{} ({})", handle.label, handle.id),
                &mut stopped_agents,
                &mut stopped_tools,
                &mut stopped_emulators,
                &mut stopped_browsers,
            );
        }

        // 2. Terminate all tracked OS process trees (graceful -> forced escalation).
        let tracked_procs: Vec<TrackedChildProcess> = {
            let mut guard = self
                .processes
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *guard)
        };
        for proc_entry in &tracked_procs {
            self.hardware.unregister_process(proc_entry.pid);
        }

        let mut terminated_pids = Vec::new();
        let mut forced_escalations = Vec::new();
        let mut remaining_alive_pids = Vec::new();
        let mut process_outcomes = Vec::new();

        for proc_entry in tracked_procs {
            let outcome = terminate_process_tree(&proc_entry.label, proc_entry.pid, 120);
            if outcome.escalated_force_kill {
                forced_escalations.push(proc_entry.pid);
            }
            terminated_pids.extend(outcome.terminated_pids.iter().copied());
            remaining_alive_pids.extend(outcome.remaining_alive_pids.iter().copied());
            push_label(
                proc_entry.kind,
                format!(
                    "{} [pid {}] ({})",
                    proc_entry.label, proc_entry.pid, proc_entry.id
                ),
                &mut stopped_agents,
                &mut stopped_tools,
                &mut stopped_emulators,
                &mut stopped_browsers,
            );
            process_outcomes.push(outcome);
        }

        // 3. Trip underlying hardware switch (also stops any PIDs registered directly on it).
        let hw_report = self
            .hardware
            .trigger_abort_with_report(store, session_id, reason)?;
        for outcome in hw_report.process_outcomes {
            if outcome.escalated_force_kill {
                forced_escalations.push(outcome.root_pid);
            }
            terminated_pids.extend(outcome.terminated_pids.iter().copied());
            remaining_alive_pids.extend(outcome.remaining_alive_pids.iter().copied());
            process_outcomes.push(outcome);
        }

        terminated_pids.sort_unstable();
        terminated_pids.dedup();
        forced_escalations.sort_unstable();
        forced_escalations.dedup();
        remaining_alive_pids.sort_unstable();
        remaining_alive_pids.dedup();

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
        let safe_reason = redact_secrets(reason);
        let summary = format!(
            "Kill switch ({}) halted {} agent(s), {} tool(s), {} emulator(s), {} browser(s), {} OS pid(s) in {} ms{}.",
            os_kill_switch_hotkey(),
            stopped_agents.len(),
            stopped_tools.len(),
            stopped_emulators.len(),
            stopped_browsers.len(),
            terminated_pids.len(),
            elapsed_ms,
            if forced_escalations.is_empty() {
                String::new()
            } else {
                format!(" ({} forced escalation(s))", forced_escalations.len())
            }
        );

        let report = KillSwitchReport {
            elapsed_ms,
            hotkey: os_kill_switch_hotkey().to_string(),
            stopped_agents,
            stopped_tools,
            stopped_emulators,
            stopped_browsers,
            terminated_pids,
            forced_escalations,
            remaining_alive_pids,
            process_outcomes,
            summary,
        };

        store.append_audit_log(
            session_id,
            "killswitch-coordinator",
            "global_kill_switch_report",
            PermissionTier::ScopedRuntime,
            "halted",
            &redact_secrets(
                &serde_json::json!({
                    "reason": safe_reason,
                    "report": report,
                })
                .to_string(),
            ),
        )?;

        Ok(report)
    }
}

fn push_label(
    kind: SubsystemKind,
    entry: String,
    agents: &mut Vec<String>,
    tools: &mut Vec<String>,
    emulators: &mut Vec<String>,
    browsers: &mut Vec<String>,
) {
    match kind {
        SubsystemKind::Agent => agents.push(entry),
        SubsystemKind::Tool => tools.push(entry),
        SubsystemKind::Emulator => emulators.push(entry),
        SubsystemKind::Browser => browsers.push(entry),
    }
}
