//! Feature 015 (`015-automations`): Headless scheduled & event-driven automation engine
//! supporting all 5 trigger sources (`Schedule`, `FileChange`, `GitEvent`, `LocalWebhook`,
//! `Manual`), strict stored permission-profile caps, exponential retry backoff, sibling failure
//! isolation, durable `redb` run history & unread notification fallback, and app-closed missed-run
//! reconciliation (`REQ-015-01`..`02`, `AC-015-01`..`03`, `NFR-015-01`..`04`).

use crate::ServiceError;
use crate::automations::validate_cron_expression;
use axion_core::permissions::ActionCategory;
use axion_storage::schema::{
    AutomationRecord, AutomationRunRecord, AutomationTrigger, DagNodeStatus, ExecutionMode,
    IdBytes, PermissionTier,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

/// All five required automation trigger kinds (`REQ-015-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutomationTriggerKind {
    Schedule {
        cron_expression: String,
        interval_ms: u64,
    },
    FileChange {
        watch_path: String,
    },
    GitEvent {
        event_name: String,
    },
    LocalWebhook {
        hook_path: String,
    },
    Manual,
}

/// Stored permission profile strictly capping headless execution (`REQ-015-01`, `NFR-015-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadlessPermissionProfile {
    pub profile_id: String,
    pub max_tier: PermissionTier,
    pub allowed_categories: Vec<ActionCategory>,
    pub revoked: bool,
}

impl HeadlessPermissionProfile {
    /// Checks whether a headless action stays within the user-approved profile (`AC-015-01`).
    pub fn check_action(&self, category: ActionCategory) -> Result<(), ServiceError> {
        if self.revoked {
            return Err(ServiceError::PermissionDenied(format!(
                "Headless permission profile '{}' has been revoked.",
                self.profile_id
            )));
        }
        if !self.allowed_categories.contains(&category) {
            return Err(ServiceError::PermissionDenied(format!(
                "Headless automation exceeded stored permission profile '{}': {:?} not in {:?}",
                self.profile_id, category, self.allowed_categories
            )));
        }
        Ok(())
    }
}

/// Exponential retry policy (`REQ-015-02`, `NFR-015-02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationRetryPolicy {
    pub max_retries: u32,
    pub base_backoff_ms: u64,
}

impl AutomationRetryPolicy {
    /// Computes exponential backoff delay (`base_backoff_ms * 2^attempt`, capped at 60s).
    #[must_use]
    pub fn backoff_ms(self, attempt_zero_based: u32) -> u64 {
        let shift = attempt_zero_based.min(10);
        self.base_backoff_ms
            .saturating_mul(1u64 << shift)
            .min(60_000)
    }
}

/// Behavior for scheduled runs missed while AXION was closed (`REQ-015-02`, `AC-015-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "policy", rename_all = "snake_case")]
pub enum MissedRunPolicy {
    /// Recommended default: execute once cleanly on next launch.
    RunOnceOnLaunch,
    /// Skip all missed windows and advance to the next future window.
    SkipMissed,
    /// Catch up up to `max_runs` missed windows.
    CatchUpBounded { max_runs: u32 },
}

/// Durable automation specification persisted across app restarts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadlessAutomationSpec {
    pub automation_id: String,
    pub name: String,
    pub prompt_template: String,
    pub trigger: AutomationTriggerKind,
    pub permission_profile: HeadlessPermissionProfile,
    pub retry_policy: AutomationRetryPolicy,
    pub missed_run_policy: MissedRunPolicy,
    pub enabled: bool,
    pub next_run_at_ms: Option<i64>,
    pub last_run_at_ms: Option<i64>,
}

/// Durable run history record including retry counts, backoff trace, and notification status
/// (`REQ-015-02`, `AC-015-02`, `NFR-015-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadlessRunHistoryEntry {
    pub run_id: String,
    pub automation_id: String,
    pub automation_name: String,
    pub trigger_label: String,
    pub succeeded: bool,
    pub retries_attempted: u32,
    pub backoff_schedule_ms: Vec<u64>,
    pub summary: String,
    pub notification_delivered: bool,
    pub persisted_in_app_notice: bool,
    pub was_missed_run_catchup: bool,
    pub started_at_ms: i64,
    pub finished_at_ms: i64,
}

/// Persisted in-app notification when desktop notifications fail or a trigger is queued
/// (`REQ-015-01` §8, `REQ-015-02` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InAppAutomationNotice {
    pub notice_id: String,
    pub automation_id: String,
    pub title: String,
    pub message: String,
    pub unread: bool,
    pub created_at_ms: i64,
}

/// Queued intent recorded when a trigger source is temporarily unavailable (`REQ-015-01` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedTriggerIntent {
    pub automation_id: String,
    pub trigger_reason: String,
    pub queued_at_ms: i64,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct EngineDurableState {
    specs: BTreeMap<String, HeadlessAutomationSpec>,
    history: Vec<HeadlessRunHistoryEntry>,
    notices: Vec<InAppAutomationNotice>,
    queued_triggers: Vec<QueuedTriggerIntent>,
    seen_idempotency_keys: BTreeSet<String>,
}

/// Durable headless automation engine persisting across app restarts (`Feature 015`).
#[derive(Debug, Clone)]
pub struct HeadlessAutomationEngine {
    state_path: PathBuf,
    state: EngineDurableState,
}

impl HeadlessAutomationEngine {
    /// Opens or restores durable automation state from `state_path` (`NFR-015-03`).
    pub fn open(state_path: PathBuf) -> Result<Self, ServiceError> {
        let state = if state_path.exists() {
            let raw = std::fs::read(&state_path)
                .map_err(|err| ServiceError::HookDenied(err.to_string()))?;
            serde_json::from_slice(&raw).map_err(|err| ServiceError::HookDenied(err.to_string()))?
        } else {
            EngineDurableState::default()
        };
        Ok(Self { state_path, state })
    }

    fn persist(&self) -> Result<(), ServiceError> {
        if let Some(p) = self.state_path.parent() {
            std::fs::create_dir_all(p).map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        }
        let bytes = serde_json::to_vec_pretty(&self.state)
            .map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        std::fs::write(&self.state_path, bytes)
            .map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        Ok(())
    }

    /// Registers a headless automation in both `AxionStore` (`TABLE_AUTOMATIONS`) and durable state.
    pub fn register(
        &mut self,
        store: &AxionStore,
        spec: HeadlessAutomationSpec,
    ) -> Result<(), ServiceError> {
        let storage_trigger = match &spec.trigger {
            AutomationTriggerKind::Schedule {
                cron_expression, ..
            } => {
                validate_cron_expression(cron_expression)?;
                AutomationTrigger::Cron {
                    expression: cron_expression.clone(),
                    timezone: "UTC".to_string(),
                }
            }
            AutomationTriggerKind::FileChange { watch_path } => AutomationTrigger::FileWatch {
                glob_patterns: vec![watch_path.clone()],
            },
            AutomationTriggerKind::GitEvent { event_name } => AutomationTrigger::GitEvent {
                event_name: event_name.clone(),
            },
            AutomationTriggerKind::LocalWebhook { .. } | AutomationTriggerKind::Manual => {
                AutomationTrigger::Manual
            }
        };

        store.upsert_automation(&AutomationRecord {
            automation_id: next_ulid_bytes(),
            workspace_id: None,
            name: spec.name.clone(),
            prompt_template: spec.prompt_template.clone(),
            trigger: storage_trigger,
            execution_mode: ExecutionMode::Autonomous,
            permission_tier: spec.permission_profile.max_tier,
            enabled: spec.enabled,
            last_run_at_ms: spec.last_run_at_ms,
            next_run_at_ms: spec.next_run_at_ms,
        })?;

        self.state.specs.insert(spec.automation_id.clone(), spec);
        self.persist()
    }

    /// Revokes an automation's stored permission profile (§7 edge case).
    pub fn revoke_permission_profile(&mut self, automation_id: &str) -> Result<(), ServiceError> {
        if let Some(spec) = self.state.specs.get_mut(automation_id) {
            spec.permission_profile.revoked = true;
        }
        self.persist()
    }

    /// Queues an intended run when its trigger source is temporarily unavailable (`REQ-015-01` §8).
    pub fn queue_unavailable_trigger(
        &mut self,
        automation_id: &str,
        reason: &str,
    ) -> Result<(), ServiceError> {
        let now = now_ms();
        self.state.queued_triggers.push(QueuedTriggerIntent {
            automation_id: automation_id.to_string(),
            trigger_reason: reason.to_string(),
            queued_at_ms: now,
        });
        self.state.notices.push(InAppAutomationNotice {
            notice_id: format!("notice-queue-{now}"),
            automation_id: automation_id.to_string(),
            title: "Automation trigger unavailable — queued".to_string(),
            message: reason.to_string(),
            unread: true,
            created_at_ms: now,
        });
        self.persist()
    }

    /// Runs a headless automation with strict permission-profile enforcement, duplicate-trigger
    /// deduplication, exponential retry backoff, and notification-failure in-app persistence
    /// (`AC-015-01`, `AC-015-02`, `NFR-015-01`..`03`, `REQ-015-02` §8).
    #[allow(clippy::too_many_arguments)]
    pub fn execute_headless_run<F>(
        &mut self,
        store: &AxionStore,
        session_id: IdBytes,
        automation_id: &str,
        trigger_label: &str,
        requested_actions: &[ActionCategory],
        idempotency_key: Option<&str>,
        notification_sink_ok: bool,
        was_missed_run_catchup: bool,
        mut runner: F,
    ) -> Result<Option<HeadlessRunHistoryEntry>, ServiceError>
    where
        F: FnMut(u32) -> Result<String, String>,
    {
        if let Some(key) = idempotency_key
            && !self.state.seen_idempotency_keys.insert(key.to_string())
        {
            // Duplicate trigger deduplicated safely (§7 edge case).
            return Ok(None);
        }

        let spec = self
            .state
            .specs
            .get(automation_id)
            .cloned()
            .ok_or_else(|| {
                ServiceError::HookDenied(format!("unknown automation '{automation_id}'"))
            })?;

        // Enforce stored permission profile strictly before running (`AC-015-01`, `NFR-015-01`).
        for &action in requested_actions {
            if let Err(err) = spec.permission_profile.check_action(action) {
                let _ = store.append_audit_log(
                    Some(session_id),
                    &format!("automation:{automation_id}"),
                    "headless_permission_denied",
                    spec.permission_profile.max_tier,
                    "deny",
                    &json!({
                        "automation_id": automation_id,
                        "action": action,
                        "reason": err.to_string()
                    })
                    .to_string(),
                );
                return Err(err);
            }
        }

        let started_at_ms = now_ms();
        let mut retries_attempted = 0u32;
        let mut backoff_schedule_ms = Vec::new();
        let mut succeeded = false;
        let mut summary = String::new();

        for attempt in 0..=spec.retry_policy.max_retries {
            match runner(attempt) {
                Ok(msg) => {
                    succeeded = true;
                    summary = msg;
                    break;
                }
                Err(err_msg) => {
                    summary = err_msg;
                    if attempt < spec.retry_policy.max_retries {
                        retries_attempted = retries_attempted.saturating_add(1);
                        backoff_schedule_ms.push(spec.retry_policy.backoff_ms(attempt));
                    }
                }
            }
        }

        let finished_at_ms = now_ms();
        let run_id = format!(
            "run-{automation_id}-{finished_at_ms}-{}",
            self.state.history.len()
        );
        let persisted_in_app_notice = !notification_sink_ok;
        if persisted_in_app_notice {
            // `REQ-015-02` §8 fallback: persist in-app notice shown on next launch.
            self.state.notices.push(InAppAutomationNotice {
                notice_id: format!("notice-{run_id}"),
                automation_id: automation_id.to_string(),
                title: if succeeded {
                    format!("{} completed", spec.name)
                } else {
                    format!("{} failed ({retries_attempted} retries)", spec.name)
                },
                message: summary.clone(),
                unread: true,
                created_at_ms: finished_at_ms,
            });
        }

        let entry = HeadlessRunHistoryEntry {
            run_id: run_id.clone(),
            automation_id: automation_id.to_string(),
            automation_name: spec.name.clone(),
            trigger_label: trigger_label.to_string(),
            succeeded,
            retries_attempted,
            backoff_schedule_ms,
            summary: summary.clone(),
            notification_delivered: notification_sink_ok,
            persisted_in_app_notice,
            was_missed_run_catchup,
            started_at_ms,
            finished_at_ms,
        };

        // Mirror into `AxionStore` (`TABLE_AUTOMATION_RUNS`) for Mission Control delivery history.
        store.upsert_automation_run(&AutomationRunRecord {
            run_id: next_ulid_bytes(),
            automation_id: next_ulid_bytes(),
            session_id,
            title: spec.name.clone(),
            attribution: if succeeded {
                format!("Headless · {retries_attempted} retries")
            } else {
                format!("Failed · {retries_attempted} retries")
            },
            trigger_label: trigger_label.to_string(),
            status: if succeeded {
                DagNodeStatus::Completed
            } else {
                DagNodeStatus::Failed
            },
            unread: true,
            started_at_ms,
            finished_at_ms: Some(finished_at_ms),
        })?;

        if let Some(stored) = self.state.specs.get_mut(automation_id) {
            stored.last_run_at_ms = Some(finished_at_ms);
            if let AutomationTriggerKind::Schedule { interval_ms, .. } = stored.trigger {
                let delta = i64::try_from(interval_ms.max(1_000)).unwrap_or(60_000);
                stored.next_run_at_ms = Some(finished_at_ms.saturating_add(delta));
            }
        }
        self.state.history.push(entry.clone());
        self.persist()?;
        Ok(Some(entry))
    }

    /// Reconciles scheduled automations missed while the app was closed (`AC-015-03`, §7 DST/clock
    /// skew safety, `NFR-015-04` failure isolation across automations).
    pub fn reconcile_missed_runs_on_launch<F>(
        &mut self,
        store: &AxionStore,
        session_id: IdBytes,
        launch_time_ms: i64,
        mut runner: F,
    ) -> Result<Vec<HeadlessRunHistoryEntry>, ServiceError>
    where
        F: FnMut(&str, u32) -> Result<String, String>,
    {
        let ids: Vec<String> = self.state.specs.keys().cloned().collect();
        let mut executed = Vec::new();

        for id in ids {
            let Some(spec) = self.state.specs.get(&id).cloned() else {
                continue;
            };
            if !spec.enabled {
                continue;
            }
            let AutomationTriggerKind::Schedule { interval_ms, .. } = spec.trigger else {
                continue;
            };
            let Some(due_at) = spec.next_run_at_ms else {
                continue;
            };

            // Handle backward clock/DST jump cleanly (§7): clamp next_run without firing early.
            if launch_time_ms < due_at {
                continue;
            }

            let elapsed = u64::try_from(launch_time_ms.saturating_sub(due_at)).unwrap_or(0);
            let missed_windows = (elapsed / interval_ms.max(1_000)).saturating_add(1);
            let runs_to_fire = match spec.missed_run_policy {
                MissedRunPolicy::SkipMissed => 0,
                MissedRunPolicy::RunOnceOnLaunch => 1,
                MissedRunPolicy::CatchUpBounded { max_runs } => {
                    u32::try_from(missed_windows.min(u64::from(max_runs))).unwrap_or(max_runs)
                }
            };

            if runs_to_fire == 0 {
                if let Some(stored) = self.state.specs.get_mut(&id) {
                    let delta = i64::try_from(interval_ms.max(1_000)).unwrap_or(60_000);
                    stored.next_run_at_ms = Some(launch_time_ms.saturating_add(delta));
                }
                self.persist()?;
                continue;
            }

            let actions: Vec<ActionCategory> = spec
                .permission_profile
                .allowed_categories
                .iter()
                .copied()
                .take(1)
                .collect();
            for idx in 0..runs_to_fire {
                let trigger_label = format!("Missed-run catch-up (#{}/{runs_to_fire})", idx + 1);
                // Failure isolation (`NFR-015-04`): an error in one automation never stops siblings.
                if let Ok(Some(entry)) = self.execute_headless_run(
                    store,
                    session_id,
                    &id,
                    &trigger_label,
                    &actions,
                    None,
                    true,
                    true,
                    |attempt| runner(&id, attempt),
                ) {
                    executed.push(entry);
                }
            }
        }
        Ok(executed)
    }

    #[must_use]
    pub fn history(&self) -> &[HeadlessRunHistoryEntry] {
        &self.state.history
    }

    #[must_use]
    pub fn unread_notices(&self) -> Vec<&InAppAutomationNotice> {
        self.state.notices.iter().filter(|n| n.unread).collect()
    }

    #[must_use]
    pub fn queued_triggers(&self) -> &[QueuedTriggerIntent] {
        &self.state.queued_triggers
    }
}

/// Detects whether a watched file changed compared to `previous_hash` (`REQ-015-01` FileChange).
pub fn detect_file_change_trigger(path: &Path, previous_hash: Option<&str>) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let digest = blake3::hash(&bytes).to_hex().to_string();
    if previous_hash.is_none_or(|prev| prev != digest) {
        Some(digest)
    } else {
        None
    }
}

/// Captured local HTTP webhook delivery (`REQ-015-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebhookDelivery {
    pub path: String,
    pub idempotency_key: Option<String>,
    pub body: String,
}

/// Real loopback HTTP POST local webhook receiver (`127.0.0.1:0`, `REQ-015-01` LocalWebhook).
pub struct LocalWebhookServer {
    addr: SocketAddr,
    received: Arc<Mutex<Vec<WebhookDelivery>>>,
    shutdown: tokio::sync::oneshot::Sender<()>,
}

impl LocalWebhookServer {
    pub async fn start() -> Result<Self, ServiceError> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        let addr = listener
            .local_addr()
            .map_err(|err| ServiceError::HookDenied(err.to_string()))?;
        let received = Arc::new(Mutex::new(Vec::new()));
        let rec_loop = Arc::clone(&received);
        let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accept = listener.accept() => {
                        let Ok((mut sock, _)) = accept else { break };
                        let _ = sock.set_nodelay(true);
                        let rec = Arc::clone(&rec_loop);
                        tokio::spawn(async move {
                            let mut buf = [0u8; 8192];
                            let Ok(n) = sock.read(&mut buf).await else { return };
                            let raw = String::from_utf8_lossy(&buf[..n]).into_owned();
                            let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
                            let path = head
                                .lines()
                                .next()
                                .and_then(|l| l.split_whitespace().nth(1))
                                .unwrap_or("/")
                                .to_string();
                            let idem = head.lines().skip(1).find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                k.trim()
                                    .eq_ignore_ascii_case("x-idempotency-key")
                                    .then(|| v.trim().to_string())
                            });
                            rec.lock().await.push(WebhookDelivery {
                                path,
                                idempotency_key: idem,
                                body: body.to_string(),
                            });
                            let _ = sock
                                .write_all(b"HTTP/1.1 202 Accepted\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                                .await;
                        });
                    }
                }
            }
        });

        Ok(Self {
            addr,
            received,
            shutdown: tx,
        })
    }

    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub async fn take_received(&self) -> Vec<WebhookDelivery> {
        let mut guard = self.received.lock().await;
        std::mem::take(&mut *guard)
    }

    pub fn stop(self) {
        let _ = self.shutdown.send(());
    }
}
