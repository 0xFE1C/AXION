//! Milestone M8 (`013-skills-marketplace`, `014-agent-teams`, `015-automations`) Acceptance Suite
//! (`TST-013-01`..`03`, `TST-014-01`..`03`, `TST-015-01`..`03`).

#![allow(clippy::expect_used)]

use axion_core::permissions::{ActionCategory, EgressAllowlist, PermissionPolicy};
use axion_services::automation_engine::{
    AutomationRetryPolicy, AutomationTriggerKind, HeadlessAutomationEngine, HeadlessAutomationSpec,
    HeadlessPermissionProfile, LocalWebhookServer, MissedRunPolicy, detect_file_change_trigger,
};
use axion_services::sandbox::{SandboxPolicy, SandboxedExecutor};
use axion_services::skills_marketplace::{
    MarketplaceSkillEntry, OfflineMarketplaceCache, SignatureVerification, SkillInstallDecision,
    create_or_edit_skill, execute_skill_script, install_marketplace_skill, load_skill_on_demand,
    prepare_marketplace_review, sign_marketplace_entry_ed25519, validate_skill_folder,
    verify_marketplace_signature,
};
use axion_services::team_orchestrator::{
    AgentWorkUnit, MergeDecisionOutcome, OrchestrationPattern, TeamAgentSpec, TeamBudgetCap,
    TeamDefinition, TeamOrchestrator, WorkspaceIsolationMode, detect_workspace_isolation,
    validate_and_resolve_team,
};
use axion_storage::schema::{AgentRole, PermissionTier};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

fn init_temp_git_repo(repo_dir: &Path) {
    std::fs::create_dir_all(repo_dir).expect("mkdir repo");
    assert!(
        Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(repo_dir)
            .status()
            .expect("git init")
            .success()
    );
    std::fs::write(repo_dir.join("README.md"), "# AXION M8 Repo\nline 1\n").expect("write readme");
    assert!(
        Command::new("git")
            .args(["add", "-A"])
            .current_dir(repo_dir)
            .status()
            .expect("git add")
            .success()
    );
    assert!(
        Command::new("git")
            .args([
                "-c",
                "user.name=AXION Test",
                "-c",
                "user.email=test@axion.local",
                "commit",
                "-m",
                "initial commit",
            ])
            .current_dir(repo_dir)
            .status()
            .expect("git commit")
            .success()
    );
}

fn generate_ed25519_keypair() -> (Vec<u8>, String) {
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("ed25519 pkcs8");
    let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("ed25519 kp");
    let pub_hex: String = kp
        .public_key()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    (pkcs8.as_ref().to_vec(), pub_hex)
}

// =========================================================================
// Feature 013 — Skills & Marketplace (`TST-013-01`..`03`)
// =========================================================================

#[tokio::test]
async fn tst_013_01_valid_skill_loads_on_demand_and_invalid_layout_rejected_with_schema_error() {
    let dir = tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("skills.redb")).expect("store");

    // 1. Create & edit a valid Open Agent Skill in-app (`REQ-013-01`).
    let skill_dir = dir.path().join("skills/release-notes");
    let skill_md = "---\nname: release-notes\ndescription: Summarize git changes cleanly\nversion: 1.2.0\nallowed-tools: [fs_read, git_log]\n---\n# Release Notes\nRead resources/template.md on demand.\n";
    let mut resources = BTreeMap::new();
    resources.insert(
        "template.md".to_string(),
        "## Changelog\n- {{item}}\n".to_string(),
    );
    let meta = create_or_edit_skill(&store, &skill_dir, skill_md, &resources, &BTreeMap::new())
        .expect("create valid skill");
    assert_eq!(meta.name, "release-notes");
    assert_eq!(meta.resources, vec!["resources/template.md"]);

    // 2. Load SKILL.md and resources lazily off-thread (`AC-013-01`, `NFR-013-04`).
    let loaded = load_skill_on_demand(&skill_dir, &["resources/template.md"])
        .await
        .expect("lazy load");
    assert!(loaded.body_markdown.contains("# Release Notes"));
    assert_eq!(
        loaded
            .loaded_resources
            .get("resources/template.md")
            .map(String::as_str),
        Some("## Changelog\n- {{item}}\n")
    );

    // Block path traversal outside skill folder.
    assert!(
        load_skill_on_demand(&skill_dir, &["../secret.txt"])
            .await
            .is_err()
    );

    // 3. Invalid skill folder stays disabled and returns exact schema violation + fix link (`REQ-013-01` §8).
    let bad_dir = dir.path().join("skills/broken-skill");
    std::fs::create_dir_all(&bad_dir).expect("mkdir");
    std::fs::write(bad_dir.join("SKILL.md"), "No frontmatter here!").expect("write bad");
    let violation = validate_skill_folder(&bad_dir).expect_err("expected schema violation");
    assert!(!violation.enabled);
    assert!(violation.violation.contains("frontmatter"));
    assert!(violation.fix_link.contains("SKILL.md"));
}

#[test]
fn tst_013_02_signed_marketplace_review_offline_cache_and_sandboxed_script_execution() {
    let dir = tempdir().expect("tempdir");
    let ws = dir.path().join("workspace");
    std::fs::create_dir_all(&ws).expect("mkdir ws");
    let store = AxionStore::open_and_migrate(dir.path().join("mkt.redb")).expect("store");
    let (pkcs8, pub_hex) = generate_ed25519_keypair();

    let mut trusted = BTreeMap::new();
    trusted.insert("axion-official".to_string(), pub_hex);
    let mut revoked = BTreeSet::new();

    let mut scripts = BTreeMap::new();
    scripts.insert("hello.sh".to_string(), "echo skill_sandbox_ok".to_string());
    let mut entry = MarketplaceSkillEntry {
        skill_id: "lint-helper".into(),
        publisher_id: "axion-official".into(),
        publisher_public_key_hex: String::new(),
        version: "1.0.0".into(),
        description: "Runs a sandboxed workspace check".into(),
        declared_permissions: vec![ActionCategory::ReadShell],
        skill_md:
            "---\nname: lint-helper\ndescription: Sandboxed check\nversion: 1.0.0\n---\nBody\n"
                .into(),
        resources: BTreeMap::new(),
        scripts,
        payload_sha256: String::new(),
        signature_hex: String::new(),
    };
    sign_marketplace_entry_ed25519(&mut entry, &pkcs8).expect("sign ed25519");

    // 1. Review shows publisher, Verified Ed25519 signature, version, declared permissions (`AC-013-02`).
    let review = prepare_marketplace_review(&entry, &trusted, &revoked, false);
    assert!(matches!(
        review.signature,
        SignatureVerification::Verified { .. }
    ));
    assert!(review.execution_allowed);

    // 2. No silent install (`NFR-013-03`): approved=false rejected.
    assert!(
        install_marketplace_skill(
            &store,
            &dir.path().join("installed"),
            &entry,
            &review,
            &SkillInstallDecision {
                approved: false,
                project_trusted: true,
                granted_permissions: vec![ActionCategory::ReadShell],
            },
            false,
        )
        .is_err()
    );

    // 3. Explicit review approval installs cleanly & runs script inside `SandboxedExecutor` (`NFR-013-02`).
    let installed = install_marketplace_skill(
        &store,
        &dir.path().join("installed"),
        &entry,
        &review,
        &SkillInstallDecision {
            approved: true,
            project_trusted: true,
            granted_permissions: vec![ActionCategory::ReadShell],
        },
        true,
    )
    .expect("approved install");

    let sandbox = SandboxedExecutor::new(SandboxPolicy::new(ws, EgressAllowlist::default()));
    let policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    let out = execute_skill_script(
        &store,
        Some(next_ulid_bytes()),
        &installed,
        "echo skill_sandbox_ok",
        ActionCategory::ReadShell,
        &policy,
        &sandbox,
        5_000,
    )
    .expect("sandboxed skill script");
    assert_eq!(out.exit_code, 0);
    assert!(out.stdout.contains("skill_sandbox_ok"));

    // 4. Tampered signature -> `UnverifiedReadOnly` (read-only inspection allowed, execution refused, `REQ-013-02` §8).
    let mut tampered = entry.clone();
    tampered.skill_md.push_str("\n# tampered\n");
    let tampered_review = prepare_marketplace_review(&tampered, &trusted, &revoked, false);
    assert!(matches!(
        tampered_review.signature,
        SignatureVerification::UnverifiedReadOnly { .. }
    ));
    let ro_installed = install_marketplace_skill(
        &store,
        &dir.path().join("installed-ro"),
        &tampered,
        &tampered_review,
        &SkillInstallDecision {
            approved: true,
            project_trusted: true,
            granted_permissions: vec![ActionCategory::ReadShell],
        },
        false,
    )
    .expect("read-only inspection install");
    assert!(!ro_installed.execution_enabled);
    assert!(
        execute_skill_script(
            &store,
            None,
            &ro_installed,
            "echo blocked",
            ActionCategory::ReadShell,
            &policy,
            &sandbox,
            5_000,
        )
        .is_err()
    );

    // 5. Offline signed registry cache stores only verified entries (`ADR-0019`, §7).
    let cache = OfflineMarketplaceCache::new(dir.path().join("cache/registry.json"));
    let saved = cache
        .save_verified_entries(&[entry.clone(), tampered], &trusted, &revoked)
        .expect("save cache");
    assert_eq!(saved, 1);
    assert_eq!(cache.load_cached_entries().expect("load cache").len(), 1);

    // 6. Revoked skill rejected immediately (§7 edge case).
    revoked.insert("lint-helper".to_string());
    assert!(matches!(
        verify_marketplace_signature(&entry, &trusted, &revoked),
        SignatureVerification::Revoked { .. }
    ));
}

#[test]
fn tst_013_03_skill_permission_escalation_denied_and_audited() {
    let dir = tempdir().expect("tempdir");
    let ws = dir.path().join("workspace");
    std::fs::create_dir_all(&ws).expect("mkdir ws");
    let store = AxionStore::open_and_migrate(dir.path().join("esc.redb")).expect("store");
    let (pkcs8, pub_hex) = generate_ed25519_keypair();
    let mut trusted = BTreeMap::new();
    trusted.insert("axion-official".to_string(), pub_hex);

    let mut entry = MarketplaceSkillEntry {
        skill_id: "readonly-helper".into(),
        publisher_id: "axion-official".into(),
        publisher_public_key_hex: String::new(),
        version: "1.0.0".into(),
        description: "Only granted ReadWorkspace".into(),
        declared_permissions: vec![ActionCategory::ReadWorkspace],
        skill_md:
            "---\nname: readonly-helper\ndescription: Read only\nallowed-tools: [shell_exec]\n---\n"
                .into(),
        resources: BTreeMap::new(),
        scripts: BTreeMap::new(),
        payload_sha256: String::new(),
        signature_hex: String::new(),
    };
    sign_marketplace_entry_ed25519(&mut entry, &pkcs8).expect("sign");

    let review = prepare_marketplace_review(&entry, &trusted, &BTreeSet::new(), false);
    let installed = install_marketplace_skill(
        &store,
        &dir.path().join("installed"),
        &entry,
        &review,
        &SkillInstallDecision {
            approved: true,
            project_trusted: true,
            granted_permissions: vec![ActionCategory::ReadWorkspace],
        },
        false,
    )
    .expect("install");

    let sandbox = SandboxedExecutor::new(SandboxPolicy::new(ws, EgressAllowlist::default()));
    let policy = PermissionPolicy::new(PermissionTier::FullAccessAutonomous);
    let sid = next_ulid_bytes();

    // Skill requests DestructiveShell beyond granted ReadWorkspace -> hard denied & logged (`AC-013-03`).
    let err = execute_skill_script(
        &store,
        Some(sid),
        &installed,
        "rm -rf /",
        ActionCategory::DestructiveShell,
        &policy,
        &sandbox,
        5_000,
    )
    .expect_err("must deny escalation");
    assert_eq!(err.code(), "AXION_ERR_PERMISSION_DENIED");

    let logs = store.list_audit_logs().expect("audit logs");
    assert!(logs.iter().any(|l| {
        l.event_type == "skill_permission_escalation"
            && l.outcome == "deny"
            && l.actor == "skill:readonly-helper"
    }));
}

// =========================================================================
// Feature 014 — Agent Teams (`TST-014-01`..`03`)
// =========================================================================

#[test]
fn tst_014_01_team_definition_validation_patterns_and_fallback_substitution() {
    let models: BTreeSet<String> = ["gpt-5.4", "claude-sonnet-4-5"]
        .into_iter()
        .map(ToString::to_string)
        .collect();
    let tools: BTreeSet<String> = ["fs_read", "fs_write", "git_diff"]
        .into_iter()
        .map(ToString::to_string)
        .collect();

    let def = TeamDefinition {
        team_id: "team-alpha".into(),
        name: "Feature Delivery Squad".into(),
        pattern: OrchestrationPattern::Supervisor {
            supervisor_agent_id: "planner".into(),
        },
        agents: vec![
            TeamAgentSpec {
                agent_id: "planner".into(),
                role: AgentRole::Architect,
                goal: "Design task breakdown".into(),
                tools: vec!["fs_read".into()],
                model_id: "claude-sonnet-4-5".into(),
                fallback_model_id: Some("gpt-5.4".into()),
            },
            TeamAgentSpec {
                agent_id: "coder".into(),
                role: AgentRole::Implementer,
                goal: "Write module".into(),
                tools: vec!["fs_write".into(), "missing_custom_tool".into()],
                model_id: "unavailable-model-x".into(),
                fallback_model_id: Some("gpt-5.4".into()),
            },
        ],
        budget_cap: TeamBudgetCap {
            max_usd: Some(2.0),
            max_tokens: 100_000,
        },
        require_human_checkpoint: true,
    };

    let resolved = validate_and_resolve_team(&def, &models, &tools, "gpt-5.4").expect("resolve");
    assert_eq!(resolved.definition.agents[1].model_id, "gpt-5.4");
    assert_eq!(resolved.substitutions.len(), 2);
    assert!(
        resolved
            .substitutions
            .iter()
            .any(|s| s.kind == "model" && s.substituted == "gpt-5.4")
    );
    assert!(
        resolved
            .substitutions
            .iter()
            .any(|s| s.kind == "tool" && s.substituted == "fs_read")
    );

    // Invalid supervisor agent rejected cleanly.
    let mut bad = def;
    bad.pattern = OrchestrationPattern::Supervisor {
        supervisor_agent_id: "nonexistent".into(),
    };
    assert!(validate_and_resolve_team(&bad, &models, &tools, "gpt-5.4").is_err());
}

#[tokio::test]
async fn tst_014_02_parallel_isolated_worktrees_reviewed_merge_conflict_surfacing_and_nongit_fallback()
 {
    let dir = tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("team.redb")).expect("store");
    let sid = next_ulid_bytes();

    // 1. Non-git workspace falls back cleanly to serialized writes with warning (`REQ-014-02` §8).
    let non_git = dir.path().join("plain_folder");
    std::fs::create_dir_all(&non_git).expect("mkdir");
    assert!(matches!(
        detect_workspace_isolation(&non_git),
        WorkspaceIsolationMode::SerializedNonGitFallback { .. }
    ));

    // 2. Real Git repo: parallel agents edit isolated worktrees; ZERO merge happens before review (`AC-014-02`).
    let repo = dir.path().join("repo");
    init_temp_git_repo(&repo);
    let wt_base = dir.path().join("worktrees");

    let models: BTreeSet<String> = ["gpt-5.4"].into_iter().map(ToString::to_string).collect();
    let tools: BTreeSet<String> = ["fs_write"].into_iter().map(ToString::to_string).collect();
    let def = TeamDefinition {
        team_id: "par-1".into(),
        name: "Parallel Coders".into(),
        pattern: OrchestrationPattern::Parallel,
        agents: vec![
            TeamAgentSpec {
                agent_id: "agent-a".into(),
                role: AgentRole::Implementer,
                goal: "Write module A".into(),
                tools: vec!["fs_write".into()],
                model_id: "gpt-5.4".into(),
                fallback_model_id: None,
            },
            TeamAgentSpec {
                agent_id: "agent-b".into(),
                role: AgentRole::Implementer,
                goal: "Write conflicting README".into(),
                tools: vec!["fs_write".into()],
                model_id: "gpt-5.4".into(),
                fallback_model_id: None,
            },
        ],
        budget_cap: TeamBudgetCap {
            max_usd: Some(5.0),
            max_tokens: 100_000,
        },
        require_human_checkpoint: false,
    };
    let resolved = validate_and_resolve_team(&def, &models, &tools, "gpt-5.4").expect("resolve");

    let (mut snap, lanes) = TeamOrchestrator::run_team(
        &store,
        sid,
        &repo,
        &wt_base,
        &resolved,
        vec![
            AgentWorkUnit {
                agent_id: "agent-a".into(),
                role: AgentRole::Implementer,
                relative_file: "README.md".into(),
                file_contents: "# AXION M8 Repo\nagent A change\n".into(),
                commit_message: "feat: agent A update".into(),
                summary_message: "Updated README on lane A".into(),
                tokens_used: 1200,
                cost_usd: Some(0.05),
                simulate_crash: false,
            },
            AgentWorkUnit {
                agent_id: "agent-b".into(),
                role: AgentRole::Implementer,
                relative_file: "README.md".into(),
                file_contents: "# AXION M8 Repo\nagent B conflicting change\n".into(),
                commit_message: "feat: agent B update".into(),
                summary_message: "Updated README on lane B".into(),
                tokens_used: 1400,
                cost_usd: Some(0.06),
                simulate_crash: false,
            },
        ],
        true,
    )
    .await
    .expect("run parallel team");

    assert_eq!(snap.overall_status, "awaiting_review");
    assert_eq!(snap.merge_tickets.len(), 2);
    // Main branch MUST still be untouched before human review (`AC-014-02`).
    let readme_before = std::fs::read_to_string(repo.join("README.md")).expect("read main");
    assert!(readme_before.contains("line 1"));

    // Approve first ticket -> merges cleanly.
    let idx_a = snap
        .merge_tickets
        .iter()
        .position(|t| t.agent_id == "agent-a")
        .expect("ticket a");
    let lane_a = lanes
        .iter()
        .find(|l| l.lane_id.ends_with("agent-a"))
        .expect("lane a");
    let res_a = TeamOrchestrator::review_and_merge_lane(
        &store,
        sid,
        &repo,
        lane_a,
        &mut snap.merge_tickets[idx_a],
        true,
    )
    .expect("merge a");
    assert!(matches!(res_a, MergeDecisionOutcome::Merged { .. }));

    // Second ticket modifies same line -> conflict surfaced explicitly, NEVER silently auto-resolved (`NFR-014-04`).
    let idx_b = snap
        .merge_tickets
        .iter()
        .position(|t| t.agent_id == "agent-b")
        .expect("ticket b");
    let lane_b = lanes
        .iter()
        .find(|l| l.lane_id.ends_with("agent-b"))
        .expect("lane b");
    let res_b = TeamOrchestrator::review_and_merge_lane(
        &store,
        sid,
        &repo,
        lane_b,
        &mut snap.merge_tickets[idx_b],
        true,
    )
    .expect("merge b conflict");
    assert!(matches!(
        res_b,
        MergeDecisionOutcome::ConflictSurfaced { .. }
    ));
    assert_eq!(snap.merge_tickets[idx_b].status, "conflict_surfaced");

    // Clean up rejected/conflicting worktree cleanly (§7).
    let _ = axion_services::worktree::GitWorktreeManager::cleanup_lane(&repo, lane_b);
}

#[tokio::test]
async fn tst_014_03_live_team_view_budget_cap_stops_team_and_crashing_agent_isolated() {
    let dir = tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("budget.redb")).expect("store");
    let sid = next_ulid_bytes();
    let ws = dir.path().join("non_git_ws");
    std::fs::create_dir_all(&ws).expect("mkdir");

    let models: BTreeSet<String> = ["gpt-5.4"].into_iter().map(ToString::to_string).collect();
    let tools: BTreeSet<String> = ["fs_write"].into_iter().map(ToString::to_string).collect();
    let def = TeamDefinition {
        team_id: "budget-1".into(),
        name: "Budget Guarded Squad".into(),
        pattern: OrchestrationPattern::Sequential,
        agents: vec![
            TeamAgentSpec {
                agent_id: "first".into(),
                role: AgentRole::Implementer,
                goal: "Exceed budget".into(),
                tools: vec!["fs_write".into()],
                model_id: "gpt-5.4".into(),
                fallback_model_id: None,
            },
            TeamAgentSpec {
                agent_id: "second".into(),
                role: AgentRole::VisualQaVerifier,
                goal: "Should be stopped by budget cap".into(),
                tools: vec!["fs_write".into()],
                model_id: "gpt-5.4".into(),
                fallback_model_id: None,
            },
        ],
        // Unavailable USD pricing (`None`) -> conservative token cap enforced (`REQ-014-03` §8, `NFR-014-02`).
        budget_cap: TeamBudgetCap {
            max_usd: None,
            max_tokens: 1_000,
        },
        require_human_checkpoint: true,
    };
    let resolved = validate_and_resolve_team(&def, &models, &tools, "gpt-5.4").expect("resolve");

    let (snap, _) = TeamOrchestrator::run_team(
        &store,
        sid,
        &ws,
        &dir.path().join("wt"),
        &resolved,
        vec![
            AgentWorkUnit {
                agent_id: "first".into(),
                role: AgentRole::Implementer,
                relative_file: "a.txt".into(),
                file_contents: "done".into(),
                commit_message: "first".into(),
                summary_message: "Used 1500 tokens".into(),
                tokens_used: 1_500,
                cost_usd: None,
                simulate_crash: false,
            },
            AgentWorkUnit {
                agent_id: "second".into(),
                role: AgentRole::VisualQaVerifier,
                relative_file: "b.txt".into(),
                file_contents: "never".into(),
                commit_message: "second".into(),
                summary_message: "Should not run".into(),
                tokens_used: 200,
                cost_usd: None,
                simulate_crash: false,
            },
        ],
        true,
    )
    .await
    .expect("run budget team");

    assert_eq!(snap.overall_status, "budget_exhausted");
    assert!(snap.budget_display_label.contains("conservative cap"));
    assert_eq!(snap.agents[1].state, "stopped_budget");
    assert!(!ws.join("b.txt").exists());

    // Crashing agent isolated cleanly without crashing host app (`NFR-014-03`).
    let (crash_snap, _) = TeamOrchestrator::run_team(
        &store,
        sid,
        &ws,
        &dir.path().join("wt2"),
        &resolved,
        vec![AgentWorkUnit {
            agent_id: "crasher".into(),
            role: AgentRole::Implementer,
            relative_file: "c.txt".into(),
            file_contents: "boom".into(),
            commit_message: "crash".into(),
            summary_message: "boom".into(),
            tokens_used: 100,
            cost_usd: None,
            simulate_crash: true,
        }],
        true,
    )
    .await
    .expect("crash isolated");
    assert_eq!(crash_snap.agents[0].state, "failed_isolated");
}

// =========================================================================
// Feature 015 — Headless Automations (`TST-015-01`..`03`)
// =========================================================================

#[tokio::test]
async fn tst_015_01_all_five_triggers_headless_permission_cap_and_revocation() {
    let dir = tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("auto1.redb")).expect("store");
    let sid = next_ulid_bytes();
    let mut engine =
        HeadlessAutomationEngine::open(dir.path().join("auto_state.json")).expect("open engine");

    let profile = HeadlessPermissionProfile {
        profile_id: "read-only-headless".into(),
        max_tier: PermissionTier::ReadOnly,
        allowed_categories: vec![ActionCategory::ReadWorkspace],
        revoked: false,
    };

    // Register automations covering all 5 trigger kinds (`REQ-015-01`).
    for (id, trig) in [
        (
            "auto-sched",
            AutomationTriggerKind::Schedule {
                cron_expression: "*/15 * * * *".into(),
                interval_ms: 900_000,
            },
        ),
        (
            "auto-file",
            AutomationTriggerKind::FileChange {
                watch_path: "README.md".into(),
            },
        ),
        (
            "auto-git",
            AutomationTriggerKind::GitEvent {
                event_name: "post-commit".into(),
            },
        ),
        (
            "auto-hook",
            AutomationTriggerKind::LocalWebhook {
                hook_path: "/hooks/auto-hook".into(),
            },
        ),
        ("auto-manual", AutomationTriggerKind::Manual),
    ] {
        engine
            .register(
                &store,
                HeadlessAutomationSpec {
                    automation_id: id.into(),
                    name: format!("Automation {id}"),
                    prompt_template: "Run check".into(),
                    trigger: trig,
                    permission_profile: profile.clone(),
                    retry_policy: AutomationRetryPolicy {
                        max_retries: 2,
                        base_backoff_ms: 100,
                    },
                    missed_run_policy: MissedRunPolicy::RunOnceOnLaunch,
                    enabled: true,
                    next_run_at_ms: Some(now_ms() + 60_000),
                    last_run_at_ms: None,
                },
            )
            .expect("register");
    }

    // Exercise FileChange trigger.
    let watched = dir.path().join("README.md");
    std::fs::write(&watched, "v1").expect("write");
    let h1 = detect_file_change_trigger(&watched, None).expect("hash 1");
    assert!(detect_file_change_trigger(&watched, Some(&h1)).is_none());
    std::fs::write(&watched, "v2").expect("write v2");
    assert!(detect_file_change_trigger(&watched, Some(&h1)).is_some());

    // Exercise real loopback HTTP POST LocalWebhook + duplicate-trigger deduplication (§7).
    let webhook = LocalWebhookServer::start().await.expect("webhook");
    let mut stream = TcpStream::connect(webhook.addr())
        .await
        .expect("connect hook");
    stream
        .write_all(
            b"POST /hooks/auto-hook HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Idempotency-Key: hook-evt-1\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
        )
        .await
        .expect("send hook");
    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp).await;
    assert!(String::from_utf8_lossy(&resp).contains("202 Accepted"));

    let deliveries = webhook.take_received().await;
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].path, "/hooks/auto-hook");
    let idem = deliveries[0].idempotency_key.as_deref();

    let first_run = engine
        .execute_headless_run(
            &store,
            sid,
            "auto-hook",
            "LocalWebhook (/hooks/auto-hook)",
            &[ActionCategory::ReadWorkspace],
            idem,
            true,
            false,
            |_| Ok("Webhook handled headlessly".into()),
        )
        .expect("run hook");
    assert!(first_run.is_some());
    // Duplicate idempotency key suppressed cleanly.
    let dup_run = engine
        .execute_headless_run(
            &store,
            sid,
            "auto-hook",
            "LocalWebhook (/hooks/auto-hook)",
            &[ActionCategory::ReadWorkspace],
            idem,
            true,
            false,
            |_| Ok("Should not re-run".into()),
        )
        .expect("dedup");
    assert!(dup_run.is_none());
    webhook.stop();

    // Any request exceeding stored permission profile is denied & audited (`AC-015-01`, `NFR-015-01`).
    let denied = engine
        .execute_headless_run(
            &store,
            sid,
            "auto-manual",
            "Manual",
            &[ActionCategory::DestructiveShell],
            None,
            true,
            false,
            |_| Ok("never".into()),
        )
        .expect_err("must deny beyond profile");
    assert_eq!(denied.code(), "AXION_ERR_PERMISSION_DENIED");

    // Revoking permission profile blocks subsequent runs (§7).
    engine
        .revoke_permission_profile("auto-manual")
        .expect("revoke");
    assert!(
        engine
            .execute_headless_run(
                &store,
                sid,
                "auto-manual",
                "Manual",
                &[ActionCategory::ReadWorkspace],
                None,
                true,
                false,
                |_| Ok("never".into()),
            )
            .is_err()
    );

    // Unavailable trigger queues intent & creates notice (`REQ-015-01` §8).
    engine
        .queue_unavailable_trigger("auto-git", "Git repository unavailable on network volume")
        .expect("queue unavailable");
    assert_eq!(engine.queued_triggers().len(), 1);
    assert!(!engine.unread_notices().is_empty());
}

#[test]
fn tst_015_02_durable_history_exponential_retry_backoff_isolation_and_notice_fallback() {
    let dir = tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("auto2.redb")).expect("store");
    let sid = next_ulid_bytes();
    let state_file = dir.path().join("auto2_state.json");
    let mut engine = HeadlessAutomationEngine::open(state_file.clone()).expect("open");

    let profile = HeadlessPermissionProfile {
        profile_id: "std".into(),
        max_tier: PermissionTier::WorkspaceWrite,
        allowed_categories: vec![ActionCategory::ReadWorkspace],
        revoked: false,
    };
    for id in ["flaky-job", "healthy-job"] {
        engine
            .register(
                &store,
                HeadlessAutomationSpec {
                    automation_id: id.into(),
                    name: id.into(),
                    prompt_template: "Run".into(),
                    trigger: AutomationTriggerKind::Manual,
                    permission_profile: profile.clone(),
                    retry_policy: AutomationRetryPolicy {
                        max_retries: 2,
                        base_backoff_ms: 250,
                    },
                    missed_run_policy: MissedRunPolicy::RunOnceOnLaunch,
                    enabled: true,
                    next_run_at_ms: None,
                    last_run_at_ms: None,
                },
            )
            .expect("register");
    }

    // 1. Failing job exhausts retries with exponential backoff (250ms, 500ms) and persists in-app
    //    notice when desktop notification fails (`NFR-015-02`, `REQ-015-02` §8).
    let fail_entry = engine
        .execute_headless_run(
            &store,
            sid,
            "flaky-job",
            "Manual",
            &[ActionCategory::ReadWorkspace],
            None,
            false,
            false,
            |attempt| Err(format!("transient failure #{attempt}")),
        )
        .expect("fail recorded")
        .expect("entry");
    assert!(!fail_entry.succeeded);
    assert_eq!(fail_entry.retries_attempted, 2);
    assert_eq!(fail_entry.backoff_schedule_ms, vec![250, 500]);
    assert!(fail_entry.persisted_in_app_notice);

    // 2. Healthy sibling runs cleanly unaffected by failed automation (`NFR-015-04`).
    let ok_entry = engine
        .execute_headless_run(
            &store,
            sid,
            "healthy-job",
            "Manual",
            &[ActionCategory::ReadWorkspace],
            None,
            true,
            false,
            |_| Ok("Completed cleanly".into()),
        )
        .expect("ok recorded")
        .expect("entry");
    assert!(ok_entry.succeeded);

    // 3. Reopen durable state -> full history and unread notice survive restart (`NFR-015-03`).
    let reopened = HeadlessAutomationEngine::open(state_file).expect("reopen");
    assert_eq!(reopened.history().len(), 2);
    assert_eq!(reopened.unread_notices().len(), 1);
}

#[test]
fn tst_015_03_missed_scheduled_runs_reconciled_on_next_launch() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("missed.redb");
    let state_file = dir.path().join("missed_state.json");
    let sid = next_ulid_bytes();

    let past_due = now_ms() - 180_000; // 3 minutes ago while app was closed.
    {
        let store = AxionStore::open_and_migrate(&db_path).expect("store");
        let mut engine = HeadlessAutomationEngine::open(state_file.clone()).expect("open");
        let profile = HeadlessPermissionProfile {
            profile_id: "sched".into(),
            max_tier: PermissionTier::ReadOnly,
            allowed_categories: vec![ActionCategory::ReadWorkspace],
            revoked: false,
        };
        engine
            .register(
                &store,
                HeadlessAutomationSpec {
                    automation_id: "catchup-once".into(),
                    name: "Morning Digest".into(),
                    prompt_template: "Summarize overnight commits".into(),
                    trigger: AutomationTriggerKind::Schedule {
                        cron_expression: "0 * * * *".into(),
                        interval_ms: 60_000,
                    },
                    permission_profile: profile.clone(),
                    retry_policy: AutomationRetryPolicy {
                        max_retries: 1,
                        base_backoff_ms: 100,
                    },
                    missed_run_policy: MissedRunPolicy::RunOnceOnLaunch,
                    enabled: true,
                    next_run_at_ms: Some(past_due),
                    last_run_at_ms: None,
                },
            )
            .expect("register catchup-once");

        engine
            .register(
                &store,
                HeadlessAutomationSpec {
                    automation_id: "skip-missed".into(),
                    name: "Live Health Ping".into(),
                    prompt_template: "Ping".into(),
                    trigger: AutomationTriggerKind::Schedule {
                        cron_expression: "* * * * *".into(),
                        interval_ms: 60_000,
                    },
                    permission_profile: profile,
                    retry_policy: AutomationRetryPolicy {
                        max_retries: 0,
                        base_backoff_ms: 100,
                    },
                    missed_run_policy: MissedRunPolicy::SkipMissed,
                    enabled: true,
                    next_run_at_ms: Some(past_due),
                    last_run_at_ms: None,
                },
            )
            .expect("register skip-missed");
    }

    // Simulate app relaunch (`AC-015-03`): reopen `AxionStore` + engine and reconcile missed runs.
    let store = AxionStore::open_and_migrate(&db_path).expect("reopen store");
    let mut engine = HeadlessAutomationEngine::open(state_file).expect("reopen engine");

    // Backward clock jump (DST) fires 0 runs safely (§7).
    let dst_runs = engine
        .reconcile_missed_runs_on_launch(&store, sid, past_due - 30_000, |_, _| Ok("nope".into()))
        .expect("dst reconcile");
    assert!(dst_runs.is_empty());

    // Normal launch past `past_due`: fires `RunOnceOnLaunch` once and skips `SkipMissed`.
    let caught_up = engine
        .reconcile_missed_runs_on_launch(&store, sid, now_ms(), |id, _| {
            Ok(format!("Caught up missed run for {id}"))
        })
        .expect("launch reconcile");
    assert_eq!(caught_up.len(), 1);
    assert_eq!(caught_up[0].automation_id, "catchup-once");
    assert!(caught_up[0].was_missed_run_catchup);
    assert!(caught_up[0].succeeded);
}
