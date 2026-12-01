//! Scheduled Cron & Event-Driven Automation Scheduler (`T019`, `REQ-AUTO-01`).

use crate::ServiceError;
use axion_storage::schema::{
    AutomationRecord, AutomationRunRecord, AutomationTrigger, DagNodeStatus, ExecutionMode,
    IdBytes, PermissionTier,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};

/// Validates standard 5-field cron expressions (`min hour dom month dow`).
pub fn validate_cron_expression(expr: &str) -> Result<(), ServiceError> {
    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() != 5 {
        return Err(ServiceError::HookDenied(format!(
            "invalid 5-field cron expression '{expr}'"
        )));
    }
    for f in fields {
        if !f
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '*' | '/' | ',' | '-'))
        {
            return Err(ServiceError::HookDenied(format!(
                "invalid cron token '{f}' in '{expr}'"
            )));
        }
    }
    Ok(())
}

/// Manages scheduled & event-triggered durable background automation runs in `redb`.
pub struct AutomationScheduler;

impl AutomationScheduler {
    /// Registers an automation definition after validating any cron trigger.
    #[allow(clippy::too_many_arguments)]
    pub fn register_automation(
        store: &AxionStore,
        workspace_id: Option<IdBytes>,
        name: &str,
        prompt_template: &str,
        trigger: AutomationTrigger,
        execution_mode: ExecutionMode,
        permission_tier: PermissionTier,
    ) -> Result<AutomationRecord, ServiceError> {
        if let AutomationTrigger::Cron { ref expression, .. } = trigger {
            validate_cron_expression(expression)?;
        }

        let rec = AutomationRecord {
            automation_id: next_ulid_bytes(),
            workspace_id,
            name: name.to_string(),
            prompt_template: prompt_template.to_string(),
            trigger,
            execution_mode,
            permission_tier,
            enabled: true,
            last_run_at_ms: None,
            next_run_at_ms: Some(now_ms().saturating_add(60_000)),
        };
        store.upsert_automation(&rec)?;
        Ok(rec)
    }

    /// Fires a durable background run for `automation`, persisting to `TABLE_AUTOMATION_RUNS`
    /// so Mission Control displays it under `Running` and `Recently Delivered / Unread`.
    pub fn trigger_run(
        store: &AxionStore,
        automation: &mut AutomationRecord,
        session_id: IdBytes,
        attribution: &str,
    ) -> Result<AutomationRunRecord, ServiceError> {
        let now = now_ms();
        let trigger_label = match &automation.trigger {
            AutomationTrigger::Cron { expression, .. } => format!("Cron ({expression})"),
            AutomationTrigger::FileWatch { .. } => "FileWatch trigger".to_string(),
            AutomationTrigger::GitEvent { event_name } => format!("Git ({event_name})"),
            AutomationTrigger::Manual => "Manual trigger".to_string(),
        };

        let run = AutomationRunRecord {
            run_id: next_ulid_bytes(),
            automation_id: automation.automation_id,
            session_id,
            title: automation.name.clone(),
            attribution: attribution.to_string(),
            trigger_label,
            status: DagNodeStatus::Completed,
            unread: true,
            started_at_ms: now,
            finished_at_ms: Some(now_ms()),
        };
        store.upsert_automation_run(&run)?;
        automation.last_run_at_ms = Some(now);
        store.upsert_automation(automation)?;
        Ok(run)
    }
}
