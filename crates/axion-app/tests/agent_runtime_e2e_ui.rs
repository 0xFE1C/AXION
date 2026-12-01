//! M2 Exit Demo & Feature 006 UI Acceptance Test (`NFR-006-02`, M2 Exit Criteria):
//! "Agent edits a repo with approvals; undo restores state" — verified end-to-end with
//! a real Git repository, off-thread async `AgentRuntime`, HITL unified-diff approval banner,
//! visible `Tasks` dock plan, headless Slint rendering + PNG evidence, and atomic Undo restoration.

use axion_app::assets::{hydrate_brand_media, resolve_assets_root};
use axion_app::{AppWindow, BrandMedia, TimelineEntryModel};
use axion_core::permissions::{
    EgressAllowlist, PermissionPolicy, PermissionRule, RuleDecision, RuleScope, SandboxLevel,
};
use axion_providers::WireProtocol;
use axion_providers::ir::ProviderEndpoint;
use axion_providers::mock::DeterministicMockProvider;
use axion_services::agent::{
    AgentBudget, AgentPlan, AgentRuntime, AgentTurnOutcome, PlanTask, PlanTaskStatus,
    scripted_text_turn,
};
use axion_services::checkpoints::WorkspaceCheckpointManager;
use axion_services::ipc::SessionService;
use axion_services::killswitch::KillSwitchCoordinator;
use axion_services::sandbox::{SandboxPolicy, SandboxedExecutor, probe_platform_sandbox};
use axion_storage::AxionStore;
use axion_storage::schema::{ExecutionMode, PermissionTier};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use tempfile::tempdir;

thread_local! {
    static PLATFORM_SET: Cell<bool> = const { Cell::new(false) };
    static LAST_WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct M2ExitUiPlatform;

impl Platform for M2ExitUiPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(1280, 820));
        LAST_WIN.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn ensure_platform() {
    PLATFORM_SET.with(|flag| {
        if !flag.get() {
            let _ = slint::platform::set_platform(Box::new(M2ExitUiPlatform));
            flag.set(true);
        }
    });
}

fn render_frame(win: &Rc<MinimalSoftwareWindow>, w: u32, h: u32) -> Vec<Rgb8Pixel> {
    win.set_size(PhysicalSize::new(w, h));
    win.request_redraw();
    let mut pixels = vec![Rgb8Pixel::default(); (w * h) as usize];
    let _ = win.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, w as usize);
    });
    pixels
}

fn init_demo_repo(repo_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(repo_dir.join("src"))?;
    std::fs::write(
        repo_dir.join("src/lib.rs"),
        "pub fn axion_banner() -> &'static str {\n    \"AXION v1 (before agent edit)\"\n}\n",
    )?;
    for args in [
        &["init"][..],
        &["config", "core.autocrlf", "false"][..],
        &["config", "user.name", "AXION Demo"][..],
        &["config", "user.email", "demo@axion.local"][..],
        &["add", "."][..],
        &["commit", "-m", "initial commit"][..],
    ] {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_dir)
            .output()?;
        if !out.status.success() {
            return Err(format!(
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            )
            .into());
        }
    }
    Ok(())
}

#[test]
fn tst_m2_exit_agent_edits_repo_with_approval_and_undo_restores_state()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();

    let dir = tempdir()?;
    let repo = dir.path().join("demo-repo");
    init_demo_repo(&repo)?;
    let original_content = std::fs::read_to_string(repo.join("src/lib.rs"))?;

    let store = AxionStore::open_and_migrate(dir.path().join("m2-exit.redb"))?;
    let session = SessionService::create_session(
        &store,
        None,
        "M2 Agent Repo Edit + Undo Demo",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;

    // Require explicit HITL approval for any `fs_edit` under `src/**` (`AC-008-01`, `AC-008-02`).
    let mut policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    policy.add_rule(PermissionRule {
        rule_id: "ask-src-edits".into(),
        tool_name: "fs_edit".into(),
        decision: RuleDecision::Ask,
        scope: RuleScope::PathGlob("src/**".into()),
        always_allow: false,
        reason: "Require operator diff approval before editing src/**".into(),
    });

    let sandbox =
        SandboxedExecutor::new(SandboxPolicy::new(repo.clone(), EgressAllowlist::default()));
    let ks = KillSwitchCoordinator::default();
    ks.arm();
    let agent_runtime = AgentRuntime::default();
    let endpoint = ProviderEndpoint {
        provider_id: "openai".into(),
        display_name: "OpenAI Mock".into(),
        protocol: WireProtocol::OpenAiResponses,
        base_url: "http://127.0.0.1:0".into(),
        secret_ref: Some("mock-key".into()),
        custom_headers: std::collections::BTreeMap::new(),
    };

    let mock = DeterministicMockProvider::with_turns(vec![
        DeterministicMockProvider::standard_tool_call_turn(
            "fs_edit",
            r#"{"path":"src/lib.rs","old_text":"AXION v1 (before agent edit)","new_text":"AXION v2 (approved agent edit)"}"#,
            "Prepared a targeted edit to src/lib.rs; requesting approval.",
        ),
        scripted_text_turn(
            "Approved edit applied to src/lib.rs with pre-edit checkpoint captured.",
            110,
            32,
        ),
    ]);

    let initial_plan = AgentPlan {
        goal: "Update axion_banner in src/lib.rs".into(),
        tasks: vec![
            PlanTask {
                id: "p1".into(),
                title: "Propose unified diff for src/lib.rs".into(),
                status: PlanTaskStatus::InProgress,
            },
            PlanTask {
                id: "p2".into(),
                title: "Apply approved edit with checkpoint".into(),
                status: PlanTaskStatus::Pending,
            },
        ],
    };

    // Execute agent turn on a background tokio runtime so the Slint UI thread never blocks (`NFR-006-02`).
    let tokio_rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let paused = tokio_rt.block_on(agent_runtime.run_turn_with_mock(
        &store,
        session.session_id,
        &mock,
        &endpoint,
        "gpt-5.4",
        "Update axion_banner in @src/lib.rs to v2",
        &policy,
        &sandbox,
        &ks,
        &AgentBudget::default(),
        Some(initial_plan),
        None,
        None,
    ))?;

    let (prompt, pending_call, step_idx, plan_paused) = match paused {
        AgentTurnOutcome::AwaitingApproval {
            prompt,
            pending_call,
            step_index,
            plan,
            ..
        } => (prompt, pending_call, step_index, plan),
        other => return Err(format!("expected AwaitingApproval, got {other:?}").into()),
    };

    // Repo file MUST remain untouched before operator approves!
    assert_eq!(
        std::fs::read_to_string(repo.join("src/lib.rs"))?,
        original_content
    );
    let diff_preview = prompt
        .unified_diff
        .as_deref()
        .ok_or("expected unified diff in HITL approval prompt")?;
    assert!(diff_preview.contains("-    \"AXION v1 (before agent edit)\""));
    assert!(diff_preview.contains("+    \"AXION v2 (approved agent edit)\""));

    // Mount real Slint `AppWindow` on main thread, show approval banner + Tasks dock + honest sandbox guarantee.
    let app = AppWindow::new()?;
    let win = LAST_WIN
        .with(|slot| slot.borrow().clone())
        .ok_or("missing software window")?;
    hydrate_brand_media(&app.global::<BrandMedia>(), &resolve_assets_root())?;
    app.set_active_route(SharedString::from("workbench"));
    app.set_wb_session_title(SharedString::from("M2 Agent Repo Edit + Undo"));
    app.set_wb_dock_tab(SharedString::from("tasks"));
    app.set_wb_dock_tasks(ModelRc::new(VecModel::from(
        plan_paused
            .display_lines()
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    )));
    let guarantee = probe_platform_sandbox();
    app.set_wb_sandbox_guarantee(SharedString::from(guarantee.summary.as_str()));
    app.set_wb_sandbox_level(SharedString::from(match guarantee.level {
        SandboxLevel::Enforced => "enforced",
        SandboxLevel::Partial => "partial",
        SandboxLevel::Unavailable => "unavailable",
    }));
    app.set_wb_has_approval(true);
    app.set_wb_approval_id(SharedString::from(prompt.approval_id.as_str()));
    app.set_wb_approval_title(SharedString::from(prompt.title.as_str()));
    app.set_wb_approval_risk(SharedString::from(prompt.risk_summary.as_str()));
    app.set_wb_approval_diff(SharedString::from(diff_preview));
    app.set_wb_approval_always_allow_scope(SharedString::from("src/lib.rs"));

    let frame_approval = render_frame(&win, 1280, 820);
    assert!(
        frame_approval
            .iter()
            .any(|p| p.r != 0 || p.g != 0 || p.b != 0)
    );

    // Operator approves once -> agent edits src/lib.rs with pre-mutation checkpoint!
    let completed = tokio_rt.block_on(agent_runtime.resume_after_approval(
        &store,
        session.session_id,
        &mock,
        &endpoint,
        "gpt-5.4",
        &pending_call,
        true,
        false,
        &mut policy,
        &sandbox,
        &ks,
        &AgentBudget::default(),
        step_idx,
        plan_paused,
    ))?;

    let (checkpoints, diffs, final_plan) = match completed {
        AgentTurnOutcome::Completed {
            checkpoints_created,
            unified_diffs,
            plan,
            ..
        } => (checkpoints_created, unified_diffs, plan),
        other => return Err(format!("expected Completed after approval, got {other:?}").into()),
    };
    assert_eq!(checkpoints.len(), 1);
    assert_eq!(diffs.len(), 1);
    assert!(
        std::fs::read_to_string(repo.join("src/lib.rs"))?
            .contains("AXION v2 (approved agent edit)")
    );

    // Update Workbench UI with completed diff card, Savepoint Rollback strip, and completed Tasks dock.
    app.set_wb_has_approval(false);
    app.set_wb_dock_tasks(ModelRc::new(VecModel::from(
        final_plan
            .display_lines()
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    )));
    app.set_wb_dock_changes(SharedString::from(diffs[0].as_str()));
    let entries = vec![
        TimelineEntryModel {
            entry_id: SharedString::from("m2-1"),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("user"),
            title: SharedString::from("Operator"),
            body: SharedString::from("Update axion_banner in @src/lib.rs to v2"),
            status: SharedString::from("done"),
            savepoint_id: SharedString::from(""),
            expanded: false,
        },
        TimelineEntryModel {
            entry_id: SharedString::from("m2-2"),
            entry_kind: SharedString::from("approval"),
            author_role: SharedString::from("system"),
            title: SharedString::from("fs_edit src/lib.rs — ApprovedOnce"),
            body: SharedString::from(
                "Operator approved unified diff under scoped rule ask-src-edits.",
            ),
            status: SharedString::from("done"),
            savepoint_id: SharedString::from(""),
            expanded: false,
        },
        TimelineEntryModel {
            entry_id: SharedString::from("m2-3"),
            entry_kind: SharedString::from("diff"),
            author_role: SharedString::from("implementer"),
            title: SharedString::from("src/lib.rs"),
            body: SharedString::from(diffs[0].as_str()),
            status: SharedString::from("done"),
            savepoint_id: SharedString::from(""),
            expanded: false,
        },
        TimelineEntryModel {
            entry_id: SharedString::from("m2-4"),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("implementer"),
            title: SharedString::from("openai/gpt-5.4"),
            body: SharedString::from(
                "Approved edit applied to src/lib.rs with pre-edit checkpoint captured.",
            ),
            status: SharedString::from("done"),
            savepoint_id: SharedString::from(&checkpoints[0][..8]),
            expanded: false,
        },
    ];
    app.set_wb_timeline(ModelRc::new(VecModel::from(entries)));

    let final_px = render_frame(&win, 1280, 820);
    assert!(final_px.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0));

    // Persist deterministic visual evidence screenshot of the M2 Workbench state.
    let evidence_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(".specs/quality/evidence/m2");
    if evidence_dir.exists() {
        let raw: Vec<u8> = final_px.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        if let Some(img) = image::RgbImage::from_raw(1280, 820, raw) {
            let _ = img.save(evidence_dir.join("m2-agent-repo-edit-workbench.png"));
        }
    }

    // Operator clicks Undo / Rollback -> repo returns to exact original Git HEAD content!
    let undo = WorkspaceCheckpointManager::undo_checkpoint(&store, &repo, &checkpoints[0])?;
    assert!(!undo.used_git_fallback);
    assert_eq!(undo.restored_files, vec!["src/lib.rs"]);
    assert_eq!(
        std::fs::read_to_string(repo.join("src/lib.rs"))?,
        original_content
    );
    let git_status = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&repo)
        .output()?;
    assert!(
        String::from_utf8_lossy(&git_status.stdout)
            .trim()
            .is_empty(),
        "expected completely clean git working tree after Undo"
    );

    Ok(())
}
