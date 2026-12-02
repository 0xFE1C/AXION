//! Milestone M8 End-to-End Workflows Demo & Mission Control UI Snapshot (`AC-014-04`, `TST-014-04`).
//!
//! Demonstrates the M8 exit criteria end-to-end:
//! *"A three-agent team ships a feature; a scheduled automation runs headless."*
//!
//! 1. Validates a 3-agent team (`Planner`, `Coder`, `Reviewer`) with a `$2.00` budget cap and
//!    mandatory human checkpoint.
//! 2. Runs the team inside a real temporary Git repository using isolated `git worktree` lanes,
//!    verifies zero merge occurs before review, honors human checkpoint + merge review approvals,
//!    and confirms the feature lands cleanly on `main`.
//! 3. Runs a headless scheduled automation alongside it via `HeadlessAutomationEngine` (persisted
//!    to `redb`).
//! 4. Renders **Mission Control** (`MissionControlView` inside `AppWindow`) headlessly displaying
//!    pending reviews (`Needs your action`), live team status/cost (`Running`), and shipped team +
//!    headless automation deliveries (`Delivery history`) -> saves
//!    `.specs/quality/evidence/m8/m8-mission-control-workflows.png`.

#![allow(clippy::expect_used)]

use axion_app::{AppWindow, ApprovalQueueItemModel, DeliveredTaskItemModel, RunningTeamItemModel};
use axion_core::permissions::ActionCategory;
use axion_services::automation_engine::{
    AutomationRetryPolicy, AutomationTriggerKind, HeadlessAutomationEngine, HeadlessAutomationSpec,
    HeadlessPermissionProfile, MissedRunPolicy,
};
use axion_services::team_orchestrator::{
    AgentWorkUnit, MergeDecisionOutcome, OrchestrationPattern, TeamAgentSpec, TeamBudgetCap,
    TeamDefinition, TeamOrchestrator, validate_and_resolve_team,
};
use axion_storage::schema::{AgentRole, PermissionTier};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use image::{ImageBuffer, Rgb};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::Once;

static INIT_PLATFORM: Once = Once::new();

thread_local! {
    static LAST_WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct M8MissionControlPlatform;

impl Platform for M8MissionControlPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(1280, 980));
        LAST_WIN.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(M8MissionControlPlatform));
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

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn init_git_repo(repo: &Path) {
    std::fs::create_dir_all(repo).expect("mkdir repo");
    assert!(
        Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(repo)
            .status()
            .expect("git init")
            .success()
    );
    std::fs::write(repo.join("README.md"), "# M8 Feature Repo\n").expect("write readme");
    assert!(
        Command::new("git")
            .args(["add", "-A"])
            .current_dir(repo)
            .status()
            .expect("git add")
            .success()
    );
    assert!(
        Command::new("git")
            .args([
                "-c",
                "user.name=AXION Demo",
                "-c",
                "user.email=demo@axion.local",
                "commit",
                "-m",
                "chore: initial commit",
            ])
            .current_dir(repo)
            .status()
            .expect("git commit")
            .success()
    );
}

#[test]
fn tst_014_04_three_agent_team_ships_feature_with_checkpoints_merge_review_and_headless_automation()
{
    ensure_headless_platform();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("m8_e2e.redb")).expect("store");
    let sid = next_ulid_bytes();
    let repo = dir.path().join("feature-repo");
    init_git_repo(&repo);
    let wt_base = dir.path().join("worktrees");

    // 1. Validate 3-agent team (`Planner`, `Coder`, `Reviewer`) with human checkpoint & $2.00 cap.
    let models: BTreeSet<String> = ["claude-sonnet-4-5", "gpt-5.4"]
        .into_iter()
        .map(ToString::to_string)
        .collect();
    let tools: BTreeSet<String> = ["fs_read", "fs_write", "git_diff"]
        .into_iter()
        .map(ToString::to_string)
        .collect();

    let team_def = TeamDefinition {
        team_id: "ship-search-feature".into(),
        name: "3-Agent Feature Squad".into(),
        pattern: OrchestrationPattern::Parallel,
        agents: vec![
            TeamAgentSpec {
                agent_id: "planner".into(),
                role: AgentRole::Architect,
                goal: "Write feature architecture notes".into(),
                tools: vec!["fs_read".into(), "fs_write".into()],
                model_id: "claude-sonnet-4-5".into(),
                fallback_model_id: Some("gpt-5.4".into()),
            },
            TeamAgentSpec {
                agent_id: "coder".into(),
                role: AgentRole::Implementer,
                goal: "Implement search filter module".into(),
                tools: vec!["fs_read".into(), "fs_write".into()],
                model_id: "gpt-5.4".into(),
                fallback_model_id: None,
            },
            TeamAgentSpec {
                agent_id: "reviewer".into(),
                role: AgentRole::SpecAuditor,
                goal: "Add verification checklist".into(),
                tools: vec!["fs_read".into(), "git_diff".into()],
                model_id: "claude-sonnet-4-5".into(),
                fallback_model_id: None,
            },
        ],
        budget_cap: TeamBudgetCap {
            max_usd: Some(2.0),
            max_tokens: 120_000,
        },
        require_human_checkpoint: true,
    };
    let resolved =
        validate_and_resolve_team(&team_def, &models, &tools, "gpt-5.4").expect("resolve");

    let (mut snap, lanes) = rt.block_on(async {
        TeamOrchestrator::run_team(
            &store,
            sid,
            &repo,
            &wt_base,
            &resolved,
            vec![
                AgentWorkUnit {
                    agent_id: "planner".into(),
                    role: AgentRole::Architect,
                    relative_file: "docs/design.md".into(),
                    file_contents: "# Search Filter Design\nSpec approved.\n".into(),
                    commit_message: "docs: search filter plan".into(),
                    summary_message: "Authored design doc in isolated worktree".into(),
                    tokens_used: 1_800,
                    cost_usd: Some(0.04),
                    simulate_crash: false,
                },
                AgentWorkUnit {
                    agent_id: "coder".into(),
                    role: AgentRole::Implementer,
                    relative_file: "src/search.rs".into(),
                    file_contents:
                        "pub fn filter_query(q: &str) -> String { q.trim().to_lowercase() }\n"
                            .into(),
                    commit_message: "feat: implement search filter".into(),
                    summary_message: "Implemented src/search.rs in isolated worktree".into(),
                    tokens_used: 3_400,
                    cost_usd: Some(0.09),
                    simulate_crash: false,
                },
                AgentWorkUnit {
                    agent_id: "reviewer".into(),
                    role: AgentRole::SpecAuditor,
                    relative_file: "docs/qa-checklist.md".into(),
                    file_contents: "- [x] All ACs verified\n".into(),
                    commit_message: "test: add QA checklist".into(),
                    summary_message: "Verified diff & added QA checklist".into(),
                    tokens_used: 1_600,
                    cost_usd: Some(0.05),
                    simulate_crash: false,
                },
            ],
            true,
        )
        .await
        .expect("run 3-agent team")
    });

    assert_eq!(snap.checkpoints.len(), 1);
    assert!(snap.checkpoints[0].approved);
    assert_eq!(snap.merge_tickets.len(), 3);
    assert_eq!(snap.overall_status, "awaiting_review");
    // Confirm ZERO files landed on `main` before review approval.
    assert!(!repo.join("src/search.rs").exists());

    // Review and merge all 3 isolated lanes cleanly (`AC-014-04`).
    for ticket in &mut snap.merge_tickets {
        let lane = lanes
            .iter()
            .find(|l| l.branch_name == ticket.branch_name)
            .expect("matching lane");
        let outcome =
            TeamOrchestrator::review_and_merge_lane(&store, sid, &repo, lane, ticket, true)
                .expect("review & merge");
        assert!(matches!(outcome, MergeDecisionOutcome::Merged { .. }));
    }
    assert!(repo.join("docs/design.md").exists());
    assert!(repo.join("src/search.rs").exists());
    assert!(repo.join("docs/qa-checklist.md").exists());

    // 2. Run a headless scheduled automation alongside it (`M8` exit criterion).
    let mut auto_engine =
        HeadlessAutomationEngine::open(dir.path().join("m8_auto.json")).expect("auto engine");
    auto_engine
        .register(
            &store,
            HeadlessAutomationSpec {
                automation_id: "nightly-audit".into(),
                name: "Nightly Security & Spec Audit".into(),
                prompt_template: "Run workspace lint and spec validator".into(),
                trigger: AutomationTriggerKind::Schedule {
                    cron_expression: "0 2 * * *".into(),
                    interval_ms: 86_400_000,
                },
                permission_profile: HeadlessPermissionProfile {
                    profile_id: "audit-readonly".into(),
                    max_tier: PermissionTier::ReadOnly,
                    allowed_categories: vec![ActionCategory::ReadWorkspace],
                    revoked: false,
                },
                retry_policy: AutomationRetryPolicy {
                    max_retries: 2,
                    base_backoff_ms: 500,
                },
                missed_run_policy: MissedRunPolicy::RunOnceOnLaunch,
                enabled: true,
                next_run_at_ms: Some(now_ms() - 120_000),
                last_run_at_ms: None,
            },
        )
        .expect("register nightly");
    let missed = auto_engine
        .reconcile_missed_runs_on_launch(&store, sid, now_ms(), |_, _| {
            Ok("0 security advisories · SDD validator OK".into())
        })
        .expect("catchup");
    assert_eq!(missed.len(), 1);
    assert!(missed[0].succeeded);

    // 3. Render live Mission Control view inside `AppWindow` and save visual evidence PNG.
    let app = AppWindow::new().expect("create AppWindow");
    let win = LAST_WIN
        .with(|slot| slot.borrow().clone())
        .expect("captured window");

    let approvals = Rc::new(VecModel::from(vec![
        ApprovalQueueItemModel {
            approval_id: SharedString::from("merge-coder"),
            title: SharedString::from("Review Merge: axion/lane/coder -> main"),
            risk_summary: SharedString::from(
                "3-Agent Feature Squad · src/search.rs (+1 line) · Isolated git worktree verified",
            ),
        },
        ApprovalQueueItemModel {
            approval_id: SharedString::from("skill-install"),
            title: SharedString::from("Review Skill Install: release-notes v1.2.0"),
            risk_summary: SharedString::from(
                "Publisher: axion-official · Ed25519 Verified · Requested: ReadShell (sandboxed)",
            ),
        },
    ]));

    let running = Rc::new(VecModel::from(vec![RunningTeamItemModel {
        run_id: SharedString::from("team-ship-search"),
        title: SharedString::from("3-Agent Feature Squad (Parallel · 3 Worktrees)"),
        team_label: SharedString::from("Planner · Coder · Reviewer · Checkpoint Approved"),
        progress_label: SharedString::from(snap.budget_display_label.as_str()),
    }]));

    let delivered = Rc::new(VecModel::from(vec![
        DeliveredTaskItemModel {
            run_id: SharedString::from("ship-search-merged"),
            title: SharedString::from("Feature Shipped: Search Filter (3/3 Worktrees Merged)"),
            attribution: SharedString::from("3-Agent Feature Squad · Human Reviewed"),
            trigger_label: SharedString::from("Parallel Team · $0.18 / $2.00 cap"),
            status: SharedString::from("done"),
            unread: true,
        },
        DeliveredTaskItemModel {
            run_id: SharedString::from(missed[0].run_id.as_str()),
            title: SharedString::from("Nightly Security & Spec Audit"),
            attribution: SharedString::from("Headless (ReadOnly profile) · 0 retries"),
            trigger_label: SharedString::from("Missed-run catch-up on launch"),
            status: SharedString::from("done"),
            unread: true,
        },
    ]));

    let approval_hits = Rc::new(Cell::new(0usize));
    let approval_hits_cb = Rc::clone(&approval_hits);
    app.on_approval_decided(move |_, _| {
        approval_hits_cb.set(approval_hits_cb.get() + 1);
    });

    app.set_active_route(SharedString::from("mission_control"));
    app.set_pending_approval_count(2);
    app.set_mc_needs_action(ModelRc::from(approvals));
    app.set_mc_running(ModelRc::from(running));
    app.set_mc_delivered(ModelRc::from(delivered));

    app.invoke_approval_decided(SharedString::from("merge-coder"), true);
    assert_eq!(approval_hits.get(), 1);

    let pixels = render_frame(&win, 1280, 980);
    let mut img_buf: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(1280, 980);
    for (idx, px) in pixels.iter().enumerate() {
        let x = (idx % 1280) as u32;
        let y = (idx / 1280) as u32;
        img_buf.put_pixel(x, y, Rgb([px.r, px.g, px.b]));
    }

    let out_dir = repo_root().join(".specs/quality/evidence/m8");
    std::fs::create_dir_all(&out_dir).expect("create evidence/m8");
    let png_path = out_dir.join("m8-mission-control-workflows.png");
    img_buf.save(&png_path).expect("save m8 screenshot");
    assert!(png_path.exists());
}
