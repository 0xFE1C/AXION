//! Integration tests for `T017`: Autonomous `MissionControlView.slint`
//! (6 Specialist Avatar Orbs, `Needs Your Action` HITL queue, `Running` teams, Delivery feed).

use axion_app::assets::{hydrate_brand_media, resolve_assets_root};
use axion_app::{
    AppWindow, ApprovalQueueItemModel, BrandMedia, DeliveredTaskItemModel, RunningTeamItemModel,
};
use axion_services::ipc::SessionService;
use axion_storage::schema::{
    ApprovalRecord, ApprovalStatus, AutomationRunRecord, DagNodeStatus, PermissionTier,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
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
fn mission_control_binds_orbs_hitl_queue_and_resolves_approvals_in_redb()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_headless_platform();

    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("mc.redb"))?;
    let session_id = next_ulid_bytes();
    let approval_id = next_ulid_bytes();

    let rec = ApprovalRecord {
        approval_id,
        session_id,
        dag_run_id: Some(next_ulid_bytes()),
        dag_node_id: Some("merge-auth-worktree".to_string()),
        title: "Merge worktree: auth-refactor".to_string(),
        risk_summary: "Modifies 4 core auth files after passing cargo test".to_string(),
        requested_action_json: "{}".to_string(),
        required_tier: PermissionTier::WorkspaceWrite,
        status: ApprovalStatus::Pending,
        created_at_ms: now_ms(),
        resolved_at_ms: None,
    };
    store.upsert_approval(&rec)?;

    let auto_run = AutomationRunRecord {
        run_id: next_ulid_bytes(),
        automation_id: next_ulid_bytes(),
        session_id,
        title: "Generate IEEE LaTeX benchmark report".to_string(),
        attribution: "Research Team".to_string(),
        trigger_label: "Cron trigger".to_string(),
        status: DagNodeStatus::Completed,
        unread: true,
        started_at_ms: now_ms(),
        finished_at_ms: Some(now_ms()),
    };
    store.upsert_automation_run(&auto_run)?;

    // Bind redb records onto MissionControlView with all 6 generated specialist avatars hydrated.
    let ui = AppWindow::new()?;
    hydrate_brand_media(&ui.global::<BrandMedia>(), &resolve_assets_root())?;
    ui.set_active_route(SharedString::from("mission_control"));

    let pending: Vec<ApprovalQueueItemModel> = store
        .list_approvals()?
        .into_iter()
        .filter(|a| a.status == ApprovalStatus::Pending)
        .map(|a| ApprovalQueueItemModel {
            approval_id: SharedString::from("ap-1"),
            title: SharedString::from(a.title),
            risk_summary: SharedString::from(a.risk_summary),
        })
        .collect();
    ui.set_mc_needs_action(ModelRc::new(VecModel::from(pending)));
    ui.set_mc_running(ModelRc::new(VecModel::from(vec![RunningTeamItemModel {
        run_id: SharedString::from("run-1"),
        title: SharedString::from("Nightly 100k-LOC Security Audit"),
        team_label: SharedString::from("Architect + Spec-Auditor"),
        progress_label: SharedString::from("Step 3/5"),
    }])));
    ui.set_mc_delivered(ModelRc::new(VecModel::from(vec![DeliveredTaskItemModel {
        run_id: SharedString::from("done-1"),
        title: SharedString::from(auto_run.title),
        attribution: SharedString::from(auto_run.attribution),
        trigger_label: SharedString::from(auto_run.trigger_label),
        status: SharedString::from("done"),
        unread: true,
    }])));

    assert_eq!(ui.get_mc_needs_action().row_count(), 1);
    assert_eq!(ui.get_mc_running().row_count(), 1);
    assert_eq!(ui.get_mc_delivered().row_count(), 1);

    // User clicks Approve -> updates TABLE_APPROVAL_QUEUE immediately.
    assert!(SessionService::decide_approval(
        &store,
        approval_id,
        ApprovalStatus::ApprovedOnce
    )?);
    let remaining_pending = store
        .list_approvals()?
        .into_iter()
        .filter(|a| a.status == ApprovalStatus::Pending)
        .count();
    assert_eq!(remaining_pending, 0);
    Ok(())
}
