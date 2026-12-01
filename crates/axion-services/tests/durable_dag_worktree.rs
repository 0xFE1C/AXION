//! Integration tests for `T012`: Acyclic DAG validation (`INV-006`), parallel isolated
//! Git worktree lanes (`INV-005`), pre-mutation `redb::Savepoint` crash recovery (`INV-004`),
//! and core-side `PermissionTier` enforcement (`INV-010`).

use axion_services::dag::{DagNodeSpec, DagPlanSpec, DurableDagRunner, PrepareNodeOutcome};
use axion_services::permissions::ActionCategory;
use axion_services::worktree::GitWorktreeManager;
use axion_storage::schema::{
    AgentRole, DagNodeStatus, ExecutionMode, PermissionTier, ReasoningEffort, SessionRecord,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

fn init_temp_git_repo(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let run = |args: &[&str]| -> Result<(), Box<dyn std::error::Error>> {
        let status = Command::new("git").args(args).current_dir(dir).status()?;
        assert!(status.success(), "git {args:?} failed");
        Ok(())
    };
    run(&["init", "-b", "main"])?;
    fs::write(dir.join("README.md"), "# AXION Test Repo\n")?;
    run(&["add", "-A"])?;
    run(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@axion.local",
        "commit",
        "-m",
        "initial commit",
    ])?;
    Ok(())
}

#[test]
fn durable_dag_worktree_rejects_cycles_isolates_parallel_lanes_and_recovers_crash()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("dag.redb"))?;
    let session_id = next_ulid_bytes();

    // 1. Cyclic DAG plan rejected BEFORE persisting (INV-006).
    let cyclic = DagPlanSpec {
        goal: "Cyclic test".to_string(),
        nodes: vec![
            DagNodeSpec {
                node_id: "A".to_string(),
                title: "Node A".to_string(),
                assigned_role: AgentRole::Implementer,
                depends_on: vec!["B".to_string()],
                verify_cmd: None,
                max_attempts: 2,
            },
            DagNodeSpec {
                node_id: "B".to_string(),
                title: "Node B".to_string(),
                assigned_role: AgentRole::Implementer,
                depends_on: vec!["A".to_string()],
                verify_cmd: None,
                max_attempts: 2,
            },
        ],
    };
    let cycle_err = DurableDagRunner::create_run(&store, session_id, None, &cyclic)
        .err()
        .ok_or("expected cycle rejection")?;
    assert_eq!(cycle_err.code(), "AXION_ERR_DAG_CYCLE");

    // 2. Parallel isolated Git worktrees merged ONLY after verify_cmd passes (INV-004, INV-005).
    let repo_dir = dir.path().join("repo");
    fs::create_dir_all(&repo_dir)?;
    init_temp_git_repo(&repo_dir)?;
    let wt_base = dir.path().join("worktrees");

    let plan = DagPlanSpec {
        goal: "Parallel feature lanes".to_string(),
        nodes: vec![
            DagNodeSpec {
                node_id: "lane-a".to_string(),
                title: "Add module A".to_string(),
                assigned_role: AgentRole::Implementer,
                depends_on: vec![],
                verify_cmd: Some("test -f mod_a.txt".to_string()),
                max_attempts: 3,
            },
            DagNodeSpec {
                node_id: "lane-b".to_string(),
                title: "Add module B".to_string(),
                assigned_role: AgentRole::Implementer,
                depends_on: vec![],
                verify_cmd: Some("test -f mod_b.txt".to_string()),
                max_attempts: 3,
            },
            DagNodeSpec {
                node_id: "verify-all".to_string(),
                title: "Final Verification".to_string(),
                assigned_role: AgentRole::SpecAuditor,
                depends_on: vec!["lane-a".to_string(), "lane-b".to_string()],
                verify_cmd: None,
                max_attempts: 2,
            },
        ],
    };
    let run = DurableDagRunner::create_run(&store, session_id, None, &plan)?;

    // Acquire two isolated Git worktrees simultaneously.
    let wt_a = GitWorktreeManager::acquire_lane(&repo_dir, &wt_base, "lane-a")?;
    let wt_b = GitWorktreeManager::acquire_lane(&repo_dir, &wt_base, "lane-b")?;
    assert_ne!(wt_a.worktree_path, wt_b.worktree_path);

    let prep_a = DurableDagRunner::prepare_node_execution(
        &store,
        session_id,
        run.run_id,
        "lane-a",
        PermissionTier::WorkspaceWrite,
        ActionCategory::WriteWorkspace,
        Some(wt_a.base_head_sha.clone()),
        Some(wt_a.worktree_path.display().to_string()),
        Some(wt_a.branch_name.clone()),
    )?;
    assert!(matches!(prep_a, PrepareNodeOutcome::Running { .. }));

    let prep_b = DurableDagRunner::prepare_node_execution(
        &store,
        session_id,
        run.run_id,
        "lane-b",
        PermissionTier::WorkspaceWrite,
        ActionCategory::WriteWorkspace,
        Some(wt_b.base_head_sha.clone()),
        Some(wt_b.worktree_path.display().to_string()),
        Some(wt_b.branch_name.clone()),
    )?;
    assert!(matches!(prep_b, PrepareNodeOutcome::Running { .. }));

    fs::write(wt_a.worktree_path.join("mod_a.txt"), "module A ready\n")?;
    fs::write(wt_b.worktree_path.join("mod_b.txt"), "module B ready\n")?;

    GitWorktreeManager::verify_and_merge_lane(
        &repo_dir,
        &wt_a,
        Some("test -f mod_a.txt"),
        "feat: add module A",
    )?;
    let promoted_after_a = DurableDagRunner::complete_node(&store, run.run_id, "lane-a")?;
    assert!(promoted_after_a.is_empty()); // Still waiting on lane-b

    GitWorktreeManager::verify_and_merge_lane(
        &repo_dir,
        &wt_b,
        Some("test -f mod_b.txt"),
        "feat: add module B",
    )?;
    let promoted_after_b = DurableDagRunner::complete_node(&store, run.run_id, "lane-b")?;
    assert_eq!(promoted_after_b, vec!["verify-all".to_string()]);
    assert!(repo_dir.join("mod_a.txt").is_file());
    assert!(repo_dir.join("mod_b.txt").is_file());

    // 3. Core-side PermissionTier gate (INV-010): ReadOnly denies WriteWorkspace; WorkspaceWrite prompts DesktopInput.
    let denied = DurableDagRunner::prepare_node_execution(
        &store,
        session_id,
        run.run_id,
        "verify-all",
        PermissionTier::ReadOnly,
        ActionCategory::WriteWorkspace,
        None,
        None,
        None,
    )
    .err()
    .ok_or("expected permission denied")?;
    assert_eq!(denied.code(), "AXION_ERR_PERMISSION_DENIED");

    let prompted = DurableDagRunner::prepare_node_execution(
        &store,
        session_id,
        run.run_id,
        "verify-all",
        PermissionTier::WorkspaceWrite,
        ActionCategory::DesktopInput,
        None,
        None,
        None,
    )?;
    assert!(matches!(
        prompted,
        PrepareNodeOutcome::AwaitingApproval { .. }
    ));
    assert_eq!(store.list_approvals()?.len(), 1);

    // 4. Crash recovery mid-node: restores pre-node Savepoint and resets interrupted RUNNING node to READY.
    store.upsert_session(&SessionRecord {
        session_id,
        workspace_id: None,
        title: "Clean Pre-Crash State".to_string(),
        execution_mode: ExecutionMode::Autonomous,
        permission_tier: PermissionTier::WorkspaceWrite,
        active_provider_id: "anthropic".to_string(),
        active_model_id: "claude-sonnet-4-5".to_string(),
        reasoning_effort: ReasoningEffort::High,
        l1_tokens_used: 100,
        l1_tokens_budget: 200_000,
        compaction_generation: 0,
        last_event_seq: 0,
        unread: false,
        archived: false,
        created_at_ms: now_ms(),
        updated_at_ms: now_ms(),
    })?;

    let crash_plan = DagPlanSpec {
        goal: "Crash test".to_string(),
        nodes: vec![DagNodeSpec {
            node_id: "crash-node".to_string(),
            title: "Mutating step".to_string(),
            assigned_role: AgentRole::Implementer,
            depends_on: vec![],
            verify_cmd: None,
            max_attempts: 3,
        }],
    };
    let crash_run = DurableDagRunner::create_run(&store, session_id, None, &crash_plan)?;
    let _running = DurableDagRunner::prepare_node_execution(
        &store,
        session_id,
        crash_run.run_id,
        "crash-node",
        PermissionTier::WorkspaceWrite,
        ActionCategory::WriteWorkspace,
        None,
        None,
        None,
    )?;

    // Simulate partial mid-node state corruption before power loss.
    let mut dirty_session = store.get_session(session_id)?.ok_or("missing")?;
    dirty_session.title = "Corrupted Mid-Crash".to_string();
    store.upsert_session(&dirty_session)?;

    let recovered = DurableDagRunner::recover_interrupted_run(&store, crash_run.run_id)?;
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].status, DagNodeStatus::Ready);

    let restored_session = store.get_session(session_id)?.ok_or("missing")?;
    assert_eq!(restored_session.title, "Clean Pre-Crash State");
    Ok(())
}
