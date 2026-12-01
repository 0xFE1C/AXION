//! Integration tests for `T019`: `SKILL.md` Loader, `axion-plugin.toml`, Slash Commands,
//! fail-closed Lifecycle Hooks (`INV-011`), and Cron/FileWatch Automations.

use axion_services::automations::AutomationScheduler;
use axion_services::extensions::{ExtensionRegistry, HookEvent, LifecycleHookRunner};
use axion_storage::schema::{AutomationTrigger, ExecutionMode, ExtensionKind, PermissionTier};
use axion_storage::{AxionStore, next_ulid_bytes};
use serde_json::json;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn extensibility_and_automations_index_skills_enforce_hooks_and_schedule_runs()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("ext.redb"))?;

    // 1. Index SKILL.md + axion-plugin.toml into TABLE_SKILLS_AND_PROCEDURES.
    let ext_root = dir.path().join(".axion");
    fs::create_dir_all(ext_root.join("skills/rust-sdd"))?;
    fs::create_dir_all(ext_root.join("plugins/release-guard"))?;

    fs::write(
        ext_root.join("skills/rust-sdd/SKILL.md"),
        "---\nname: rust-sdd\ndescription: Contract-first Rust SDD workflow\nversion: 1.2.0\n---\nAlways run cargo clippy -D warnings.\n",
    )?;
    fs::write(
        ext_root.join("plugins/release-guard/axion-plugin.toml"),
        "id = \"release-guard\"\nname = \"Release Guard\"\nversion = \"0.2.0\"\npermissions = [\"workspace_write\"]\ncommands = [\"/release-check\"]\nhooks = [\"pre-merge-audit\"]\n",
    )?;

    let indexed = ExtensionRegistry::index_extensions_dir(&store, &ext_root)?;
    assert_eq!(indexed, 2);
    assert_eq!(
        store.list_extensions_by_kind(ExtensionKind::Skill)?.len(),
        1
    );
    assert_eq!(
        store.list_extensions_by_kind(ExtensionKind::Plugin)?.len(),
        1
    );
    assert_eq!(
        store
            .list_extensions_by_kind(ExtensionKind::SlashCommand)?
            .len(),
        1
    );
    assert_eq!(
        store
            .list_extensions_by_kind(ExtensionKind::LifecycleHook)?
            .len(),
        1
    );

    // 2. Lifecycle Hook returning decision: deny blocks with AXION_ERR_HOOK_DENIED + AuditLog (INV-011).
    let session_id = next_ulid_bytes();
    let deny_err = LifecycleHookRunner::run_hook(
        &store,
        Some(session_id),
        HookEvent::PreToolUse,
        "printf '{\"decision\":\"deny\",\"reason\":\"secret pattern detected\"}'",
        "/workspace",
        json!({"tool": "write_file"}),
        PermissionTier::WorkspaceWrite,
        2_000,
    )
    .await
    .err()
    .ok_or("expected hook denial")?;
    assert_eq!(deny_err.code(), "AXION_ERR_HOOK_DENIED");
    assert!(
        store
            .list_audit_logs()?
            .iter()
            .any(|a| a.event_type == "PreToolUse" && a.outcome == "deny")
    );

    // Hook returning allow succeeds cleanly.
    let allowed = LifecycleHookRunner::run_hook(
        &store,
        Some(session_id),
        HookEvent::PreMerge,
        "printf '{\"decision\":\"allow\",\"reason\":\"clean\"}'",
        "/workspace",
        json!({"branch": "axion/lane/1"}),
        PermissionTier::WorkspaceWrite,
        2_000,
    )
    .await?;
    assert_eq!(allowed.decision, "allow");

    // 3. Cron Automation registration & durable background run persistence.
    let mut auto = AutomationScheduler::register_automation(
        &store,
        None,
        "Nightly Security Audit",
        "Audit all workspace dependencies",
        AutomationTrigger::Cron {
            expression: "0 2 * * *".to_string(),
            timezone: "UTC".to_string(),
        },
        ExecutionMode::AgentTeam,
        PermissionTier::ReadOnly,
    )?;
    let run = AutomationScheduler::trigger_run(&store, &mut auto, session_id, "Security Team")?;
    assert!(run.unread);
    assert_eq!(run.title, "Nightly Security Audit");
    assert_eq!(run.trigger_label, "Cron (0 2 * * *)");
    Ok(())
}
