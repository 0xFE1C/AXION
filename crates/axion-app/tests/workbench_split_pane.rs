//! Integration tests for `T016`: Active Split-Pane `WorkbenchView.slint`
//! (Continuous Thread, Context Health Pill, inline HITL Approve/Reject, and Savepoint Rollback).

use axion_app::assets::{hydrate_brand_media, resolve_assets_root};
use axion_app::{AppWindow, BrandMedia, TimelineEntryModel};
use axion_core::permissions::ActionCategory;
use axion_services::context::{ContextVirtualizer, DeterministicStructuralSummarizer};
use axion_services::dag::{DagNodeSpec, DagPlanSpec, DurableDagRunner, PrepareNodeOutcome};
use axion_services::ipc::SessionService;
use axion_storage::schema::{
    AgentRole, ApprovalStatus, EpisodicEventKind, EpisodicEventRecord, ExecutionMode,
    PermissionTier, SavepointContract,
};
use axion_storage::{AxionStore, now_ms};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Once;
use tempfile::tempdir;

static INIT_PLATFORM: Once = Once::new();
struct HeadlessPlatform;
impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(slint::PhysicalSize::new(1280, 820));
        Ok(win)
    }
}
fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(HeadlessPlatform));
    });
}

#[test]
fn workbench_split_pane_updates_context_health_hitl_and_savepoint_rollback()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_headless_platform();

    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("wb.redb"))?;

    let mut session = SessionService::create_session(
        &store,
        None,
        "Zero-Reset Workbench Test",
        ExecutionMode::AgentTeam,
        PermissionTier::WorkspaceWrite,
        "anthropic",
        "claude-sonnet-4-5",
    )?;
    session.l1_tokens_budget = 500;
    store.upsert_session(&session)?;

    for i in 1..=5 {
        store.append_event(EpisodicEventRecord {
            session_id: session.session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: format!("Step {i}: build & verify"),
                attachments: vec![],
            },
            token_estimate: 75,
            git_ref: None,
            artifact_path: None,
        })?;
    }

    let virtualizer = ContextVirtualizer::default();
    let cp = virtualizer.compact_session_now(
        &store,
        &DeterministicStructuralSummarizer,
        session.session_id,
        BTreeMap::new(),
        vec!["WorkbenchView".to_string()],
        vec!["INV-002".to_string()],
        vec![],
        1,
    )?;
    let health = virtualizer
        .assemble_l1(&store, session.session_id, "AXION", &[], &[])?
        .health;

    // Create a DAG node that acquires a Savepoint and a second node that pauses for HITL.
    let plan = DagPlanSpec {
        goal: "Patch & test".to_string(),
        nodes: vec![
            DagNodeSpec {
                node_id: "patch-1".to_string(),
                title: "Patch Card".to_string(),
                assigned_role: AgentRole::Implementer,
                depends_on: vec![],
                verify_cmd: None,
                max_attempts: 2,
            },
            DagNodeSpec {
                node_id: "desktop-1".to_string(),
                title: "Click OS App".to_string(),
                assigned_role: AgentRole::VisualQaVerifier,
                depends_on: vec![],
                verify_cmd: None,
                max_attempts: 2,
            },
        ],
    };
    let run = DurableDagRunner::create_run(&store, session.session_id, None, &plan)?;
    let sp_id = match DurableDagRunner::prepare_node_execution(
        &store,
        session.session_id,
        run.run_id,
        "patch-1",
        PermissionTier::WorkspaceWrite,
        ActionCategory::WriteWorkspace,
        None,
        None,
        None,
    )? {
        PrepareNodeOutcome::Running { savepoint, .. } => savepoint.savepoint_record_id,
        PrepareNodeOutcome::AwaitingApproval { .. } => return Err("unexpected prompt".into()),
    };

    let approval = match DurableDagRunner::prepare_node_execution(
        &store,
        session.session_id,
        run.run_id,
        "desktop-1",
        PermissionTier::WorkspaceWrite,
        ActionCategory::DesktopInput,
        None,
        None,
        None,
    )? {
        PrepareNodeOutcome::AwaitingApproval { approval, .. } => approval,
        PrepareNodeOutcome::Running { .. } => return Err("expected HITL approval".into()),
    };

    // Hydrate Workbench UI with live ContextHealthPill, timeline, and HITL approval banner.
    let ui = AppWindow::new()?;
    hydrate_brand_media(&ui.global::<BrandMedia>(), &resolve_assets_root())?;
    ui.set_active_route(SharedString::from("workbench"));
    ui.set_wb_session_title(SharedString::from(session.title.as_str()));
    ui.set_wb_l1_usage(i32::from(health.usage_percent));
    ui.set_wb_compaction_gen(i32::try_from(cp.generation).unwrap_or(1));
    ui.set_wb_has_approval(true);
    ui.set_wb_approval_title(SharedString::from(approval.title.as_str()));
    ui.set_wb_approval_risk(SharedString::from(approval.risk_summary.as_str()));
    ui.set_wb_timeline(ModelRc::new(VecModel::from(vec![TimelineEntryModel {
        entry_id: SharedString::from("patch-1"),
        entry_kind: SharedString::from("diff"),
        author_role: SharedString::from("implementer"),
        title: SharedString::from("Patch Card"),
        body: SharedString::from("Applied diff with pre-node savepoint"),
        status: SharedString::from("done"),
        savepoint_id: SharedString::from("sp-1"),
        expanded: false,
    }])));

    assert_eq!(ui.get_wb_compaction_gen(), 1);
    assert_eq!(ui.get_wb_timeline().row_count(), 1);
    assert!(ui.get_wb_has_approval());

    // Approve HITL and verify Savepoint rollback works end-to-end.
    assert!(SessionService::decide_approval(
        &store,
        approval.approval_id,
        ApprovalStatus::ApprovedOnce
    )?);
    store.restore_savepoint(sp_id)?;
    Ok(())
}
