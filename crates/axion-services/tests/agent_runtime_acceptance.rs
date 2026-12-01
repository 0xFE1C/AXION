//! Feature 006 (`006-agent-runtime`) Acceptance Test Suite
//! (`TST-006-01`..`TST-006-06`, `AC-006-01`..`AC-006-06`, `NFR-006-01`..`04`).

use axion_core::permissions::{
    EgressAllowlist, PermissionPolicy, PermissionRule, RuleDecision, RuleScope,
};
use axion_providers::WireProtocol;
use axion_providers::ir::{CanonicalStreamEvent, ProviderEndpoint, UsageMetrics};
use axion_providers::mock::{DeterministicMockProvider, ScriptedTurn};
use axion_services::ServiceError;
use axion_services::agent::{
    AgentBudget, AgentPlan, AgentRuntime, AgentTurnOutcome, BudgetLimitKind,
    CONSERVATIVE_FALLBACK_MAX_STEPS, PlanTask, PlanTaskStatus, scripted_text_turn,
};
use axion_services::checkpoints::WorkspaceCheckpointManager;
use axion_services::context::{
    CompactionInput, CompactionSummarizer, ContextVirtualizer, DeterministicStructuralSummarizer,
    MAX_COMPACT_BATCH_EVENTS, PinnedContextItem, PinnedContextKind,
};
use axion_services::ipc::SessionService;
use axion_services::killswitch::{CancellationSignal, KillSwitchCoordinator};
use axion_services::sandbox::{SandboxPolicy, SandboxedExecutor};
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, ExecutionMode, PermissionTier,
};
use axion_storage::{AxionStore, now_ms};
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use tempfile::tempdir;

fn mock_endpoint() -> ProviderEndpoint {
    ProviderEndpoint {
        provider_id: "openai".into(),
        display_name: "OpenAI Mock".into(),
        protocol: WireProtocol::OpenAiResponses,
        base_url: "http://127.0.0.1:0".into(),
        secret_ref: Some("mock-key".into()),
        custom_headers: std::collections::BTreeMap::new(),
    }
}

fn init_temp_git_repo(repo_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(repo_dir.join("src"))?;
    std::fs::write(
        repo_dir.join("src/lib.rs"),
        "pub fn greeting() -> &'static str {\n    \"hello v1\"\n}\n",
    )?;
    for args in [
        &["init"][..],
        &["config", "core.autocrlf", "false"][..],
        &["config", "user.name", "AXION Test"][..],
        &["config", "user.email", "test@axion.local"][..],
        &["add", "."][..],
        &["commit", "-m", "init repo"][..],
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

#[tokio::test]
async fn tst_006_01_streaming_turn_cancels_within_1s_and_preserves_partial_transcript()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let workspace = dir.path().join("ws");
    std::fs::create_dir_all(&workspace)?;
    let store = AxionStore::open_and_migrate(dir.path().join("f006-01.redb"))?;
    let session = SessionService::create_session(
        &store,
        None,
        "Cancel Test",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;

    let runtime = AgentRuntime::default();
    let policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    let sandbox = SandboxedExecutor::new(SandboxPolicy::new(workspace, EgressAllowlist::default()));
    let ks = KillSwitchCoordinator::default();
    ks.arm();

    // Stream 12 incremental chunks with 30ms spacing; cancel mid-stream.
    let mut events = vec![CanonicalStreamEvent::ResponseId("resp-cancel".into())];
    for i in 0..12 {
        events.push(CanonicalStreamEvent::TextDelta(format!("chunk_{i} ")));
    }
    events.push(CanonicalStreamEvent::Completed {
        stop_reason: "stop".into(),
    });
    let mock = DeterministicMockProvider::with_turns(vec![
        ScriptedTurn::Events(events),
        scripted_text_turn("Session remained usable after cancellation.", 20, 10),
    ]);

    let cancel = CancellationSignal::default();
    let cancel_bg = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(85)).await;
        cancel_bg.cancel();
    });

    let outcome = runtime
        .run_turn_with_mock(
            &store,
            session.session_id,
            &mock,
            &mock_endpoint(),
            "gpt-5.4",
            "Stream a long explanation",
            &policy,
            &sandbox,
            &ks,
            &AgentBudget::default(),
            None,
            Some(cancel),
            Some(Duration::from_millis(30)),
        )
        .await?;

    match outcome {
        AgentTurnOutcome::Cancelled {
            elapsed_ms,
            partial_text,
            session_usable,
            ..
        } => {
            println!("TST-006-01 cancel elapsed={elapsed_ms}ms partial='{partial_text}'");
            assert!(
                elapsed_ms <= 1_000,
                "NFR-006-01 violated: cancel took {elapsed_ms}ms"
            );
            assert!(session_usable);
            assert!(
                partial_text.contains("chunk_0"),
                "partial transcript text must be preserved"
            );
        }
        other => return Err(format!("expected Cancelled outcome, got {other:?}").into()),
    }

    // Confirm partial transcript persisted in `redb`.
    let persisted = store.list_events(session.session_id, 0, usize::MAX)?;
    assert!(persisted.iter().any(|e| matches!(
        &e.kind,
        EpisodicEventKind::AssistantMessage { text, .. } if text.contains("chunk_0") && text.contains("[cancelled]")
    )));

    // Confirm the session stays usable for a follow-up turn (`REQ-006-01` §8).
    let followup = runtime
        .run_turn_with_mock(
            &store,
            session.session_id,
            &mock,
            &mock_endpoint(),
            "gpt-5.4",
            "Continue cleanly",
            &policy,
            &sandbox,
            &ks,
            &AgentBudget::default(),
            None,
            None,
            None,
        )
        .await?;
    assert!(matches!(followup, AgentTurnOutcome::Completed { .. }));

    Ok(())
}

struct AlwaysFailSummarizer;

impl CompactionSummarizer for AlwaysFailSummarizer {
    fn summarize(&self, _input: &CompactionInput) -> Result<String, ServiceError> {
        Err(ServiceError::CompactionFailed(
            "simulated summarizer failure".into(),
        ))
    }
}

#[test]
fn tst_006_02_compaction_updates_tokens_and_preserves_pinned_and_mentions()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let workspace = dir.path().join("ws");
    std::fs::create_dir_all(workspace.join("docs"))?;
    std::fs::write(workspace.join("Cargo.toml"), "[package]\nname = \"demo\"\n")?;
    std::fs::write(workspace.join("docs/arch.md"), "# Architecture Notes\n")?;

    let store = AxionStore::open_and_migrate(dir.path().join("f006-02.redb"))?;
    let prior_session = SessionService::create_session(
        &store,
        None,
        "Earlier Design Session",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let mut prior_hex = String::new();
    for b in prior_session.session_id {
        use std::fmt::Write as _;
        let _ = write!(&mut prior_hex, "{b:02x}");
    }

    let mut session = SessionService::create_session(
        &store,
        None,
        "Compaction Session",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    session.l1_tokens_budget = 600;
    store.upsert_session(&session)?;

    let sandbox = SandboxedExecutor::new(SandboxPolicy::new(
        workspace.clone(),
        EgressAllowlist::new(vec!["docs.rs".to_string()], false),
    ));

    // Pin manual context + resolve `@` mentions of file, folder, URL, and earlier session (`REQ-006-02`).
    ContextVirtualizer::pin_context_item(
        &store,
        session.session_id,
        PinnedContextItem {
            pin_id: "manual-invariant-1".into(),
            kind: PinnedContextKind::ManualPin,
            label: "INV-PINNED".into(),
            content: "Never remove ACID savepoints".into(),
            token_estimate: 8,
        },
    )?;
    let resolved = ContextVirtualizer::resolve_and_pin_mentions(
        &store,
        session.session_id,
        &workspace,
        &format!("Inspect @Cargo.toml @docs @url:https://docs.rs/slint @session:{prior_hex}"),
        Some(&sandbox),
    )?;
    assert_eq!(resolved.len(), 4);

    // Push L1 over budget with 40 bulky turns.
    for i in 0..40 {
        store.append_event(EpisodicEventRecord {
            session_id: session.session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: format!("Turn {i}: {}", "verbose context line ".repeat(12)),
                attachments: Vec::new(),
            },
            token_estimate: 64,
            git_ref: None,
            artifact_path: None,
        })?;
    }

    let cv = ContextVirtualizer::default();
    let report = cv.compact_to_budget(
        &store,
        &DeterministicStructuralSummarizer,
        session.session_id,
        "System prompt",
        2,
    )?;
    println!("TST-006-02 compaction: {report:?}");
    assert!(report.tokens_before > report.tokens_budget);
    assert!(report.tokens_after <= report.tokens_budget);
    assert_eq!(report.preserved_pinned_count, 5);

    // Verify every pinned item and all 4 resolved `@` mentions survive in assembled L1!
    let assembled = cv.assemble_l1(&store, session.session_id, "System prompt", &[], &[])?;
    assert!(
        assembled
            .system_prompt
            .contains("Never remove ACID savepoints")
    );
    assert!(assembled.system_prompt.contains("@Cargo.toml"));
    assert!(assembled.system_prompt.contains("@docs"));
    assert!(
        assembled
            .system_prompt
            .contains("@url:https://docs.rs/slint")
    );
    assert!(assembled.system_prompt.contains("Earlier Design Session"));

    // REQ-006-02 §8 fallback: when compaction fails, return clear error with manual trim candidates.
    for i in 0..20 {
        store.append_event(EpisodicEventRecord {
            session_id: session.session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: format!("Overflow turn {i}: {}", "x".repeat(200)),
                attachments: Vec::new(),
            },
            token_estimate: 80,
            git_ref: None,
            artifact_path: None,
        })?;
    }
    let err = cv
        .compact_to_budget(
            &store,
            &AlwaysFailSummarizer,
            session.session_id,
            "System prompt",
            1,
        )
        .err()
        .ok_or("expected compaction failure fallback")?;
    assert_eq!(err.code(), "AXION_ERR_COMPACTION_FAILED");
    assert!(err.to_string().contains("Manual context trimming"));

    Ok(())
}

#[tokio::test]
async fn tst_006_03_resume_fork_checkpoint_and_atomic_undo()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let repo = dir.path().join("repo");
    init_temp_git_repo(&repo)?;
    let original_lib = std::fs::read_to_string(repo.join("src/lib.rs"))?;

    let store = AxionStore::open_and_migrate(dir.path().join("f006-03.redb"))?;
    let session = SessionService::create_session(
        &store,
        None,
        "Checkpoint & Fork Session",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;

    let runtime = AgentRuntime::default();
    let policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    let sandbox =
        SandboxedExecutor::new(SandboxPolicy::new(repo.clone(), EgressAllowlist::default()));
    let ks = KillSwitchCoordinator::default();
    ks.arm();

    let mock = DeterministicMockProvider::with_turns(vec![
        DeterministicMockProvider::standard_tool_call_turn(
            "fs_edit",
            r#"{"path":"src/lib.rs","old_text":"hello v1","new_text":"hello v2"}"#,
            "Updating greeting to v2.",
        ),
        DeterministicMockProvider::standard_tool_call_turn(
            "fs_write",
            r#"{"path":"src/helper.rs","content":"pub fn helper() -> u32 { 42 }\n"}"#,
            "Creating helper module.",
        ),
        scripted_text_turn("Edited src/lib.rs and added src/helper.rs.", 60, 20),
    ]);

    let outcome = runtime
        .run_turn_with_mock(
            &store,
            session.session_id,
            &mock,
            &mock_endpoint(),
            "gpt-5.4",
            "Update greeting and add helper",
            &policy,
            &sandbox,
            &ks,
            &AgentBudget::default(),
            None,
            None,
            None,
        )
        .await?;

    let checkpoints = match outcome {
        AgentTurnOutcome::Completed {
            checkpoints_created,
            ..
        } => checkpoints_created,
        other => return Err(format!("expected Completed, got {other:?}").into()),
    };
    assert_eq!(checkpoints.len(), 2);
    assert!(std::fs::read_to_string(repo.join("src/lib.rs"))?.contains("hello v2"));
    assert!(repo.join("src/helper.rs").exists());

    // Fork the session and verify both parent and fork resume independently (`AC-006-03`).
    let fork_id = AgentRuntime::fork_session(&store, session.session_id, None, "Forked Session")?;
    let resumed_parent = AgentRuntime::resume_session(&store, session.session_id)?;
    let resumed_fork = AgentRuntime::resume_session(&store, fork_id)?;
    assert_eq!(resumed_parent.events.len(), resumed_fork.events.len());
    assert_eq!(resumed_fork.checkpoints.len(), 2);

    // Undo checkpoints in reverse order -> created file removed & edited file restored byte-for-byte!
    let undo_helper = WorkspaceCheckpointManager::undo_checkpoint(&store, &repo, &checkpoints[1])?;
    assert!(!undo_helper.used_git_fallback);
    assert_eq!(undo_helper.removed_created_files, vec!["src/helper.rs"]);
    assert!(!repo.join("src/helper.rs").exists());

    let undo_lib = WorkspaceCheckpointManager::undo_checkpoint(&store, &repo, &checkpoints[0])?;
    assert!(!undo_lib.used_git_fallback);
    assert_eq!(undo_lib.restored_files, vec!["src/lib.rs"]);
    assert_eq!(
        std::fs::read_to_string(repo.join("src/lib.rs"))?.replace("\r\n", "\n"),
        original_lib.replace("\r\n", "\n")
    );

    // REQ-006-03 §8 fallback: missing checkpoint falls back to git status/checkout & warns about untracked files.
    std::fs::write(repo.join("src/lib.rs"), "// dirty tracked edit\n")?;
    std::fs::write(
        repo.join("untracked_note.txt"),
        "cannot be git-checked-out\n",
    )?;
    let fallback_undo =
        WorkspaceCheckpointManager::undo_checkpoint(&store, &repo, "missing-checkpoint-id")?;
    assert!(fallback_undo.used_git_fallback);
    assert!(fallback_undo.warning.is_some());
    assert!(
        fallback_undo
            .unrestorable_files
            .contains(&"untracked_note.txt".to_string())
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("src/lib.rs"))?.replace("\r\n", "\n"),
        original_lib.replace("\r\n", "\n")
    );

    Ok(())
}

#[tokio::test]
async fn tst_006_04_visible_plan_and_step_token_cost_time_budgets()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let workspace = dir.path().join("ws");
    std::fs::create_dir_all(&workspace)?;
    std::fs::write(workspace.join("a.txt"), "alpha")?;
    let store = AxionStore::open_and_migrate(dir.path().join("f006-04.redb"))?;
    let policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    let sandbox = SandboxedExecutor::new(SandboxPolicy::new(workspace, EgressAllowlist::default()));
    let ks = KillSwitchCoordinator::default();
    ks.arm();
    let runtime = AgentRuntime::default();

    // 1. Step budget exceeded + visible plan persisted.
    let s1 = SessionService::create_session(
        &store,
        None,
        "Step Budget",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let mock_steps = DeterministicMockProvider::with_turns(vec![
        DeterministicMockProvider::standard_tool_call_turn(
            "fs_read",
            r#"{"path":"a.txt"}"#,
            "Step 1",
        ),
        DeterministicMockProvider::standard_tool_call_turn(
            "fs_read",
            r#"{"path":"a.txt"}"#,
            "Step 2",
        ),
    ]);
    let plan = AgentPlan {
        goal: "Audit files".into(),
        tasks: vec![
            PlanTask {
                id: "t1".into(),
                title: "Read a.txt".into(),
                status: PlanTaskStatus::InProgress,
            },
            PlanTask {
                id: "t2".into(),
                title: "Summarize findings".into(),
                status: PlanTaskStatus::Pending,
            },
        ],
    };
    let out_step = runtime
        .run_turn_with_mock(
            &store,
            s1.session_id,
            &mock_steps,
            &mock_endpoint(),
            "gpt-5.4",
            "Run bounded steps",
            &policy,
            &sandbox,
            &ks,
            &AgentBudget {
                max_steps: 1,
                ..AgentBudget::default()
            },
            Some(plan),
            None,
            None,
        )
        .await?;
    match out_step {
        AgentTurnOutcome::BudgetExceeded {
            limit_hit, plan, ..
        } => {
            assert_eq!(limit_hit.kind, BudgetLimitKind::Steps);
            assert_eq!(plan.display_lines().len(), 2);
            assert!(AgentRuntime::load_plan(&store, s1.session_id)?.is_some());
        }
        other => return Err(format!("expected Steps BudgetExceeded, got {other:?}").into()),
    }

    // 2. Token budget exceeded.
    let s2 = SessionService::create_session(
        &store,
        None,
        "Token Budget",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let mock_tokens = DeterministicMockProvider::with_turns(vec![
        DeterministicMockProvider::standard_tool_call_turn(
            "fs_read",
            r#"{"path":"a.txt"}"#,
            "Heavy step",
        ),
        scripted_text_turn("never reached", 10, 10),
    ]);
    let out_tok = runtime
        .run_turn_with_mock(
            &store,
            s2.session_id,
            &mock_tokens,
            &mock_endpoint(),
            "gpt-5.4",
            "Token test",
            &policy,
            &sandbox,
            &ks,
            &AgentBudget {
                max_tokens: 100,
                ..AgentBudget::default()
            },
            None,
            None,
            None,
        )
        .await?;
    assert!(matches!(
        out_tok,
        AgentTurnOutcome::BudgetExceeded {
            limit_hit: axion_services::agent::BudgetLimitHit {
                kind: BudgetLimitKind::Tokens,
                ..
            },
            ..
        }
    ));

    // 3. Cost budget exceeded (gpt-5.4 pricing triggers USD limit).
    let s3 = SessionService::create_session(
        &store,
        None,
        "Cost Budget",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let expensive_turn = ScriptedTurn::Events(vec![
        CanonicalStreamEvent::ToolCallStart {
            index: 0,
            tool_call_id: "c1".into(),
            tool_name: "fs_read".into(),
        },
        CanonicalStreamEvent::ToolCallArgsDelta {
            index: 0,
            arguments_delta: r#"{"path":"a.txt"}"#.into(),
        },
        CanonicalStreamEvent::Usage(UsageMetrics {
            input_tokens: 100_000,
            output_tokens: 50_000,
            cache_read_tokens: 0,
            cache_creation_tokens: 0,
            reasoning_tokens: 0,
        }),
        CanonicalStreamEvent::Completed {
            stop_reason: "tool_calls".into(),
        },
    ]);
    let mock_cost = DeterministicMockProvider::with_turns(vec![
        expensive_turn,
        scripted_text_turn("never reached", 10, 10),
    ]);
    let out_cost = runtime
        .run_turn_with_mock(
            &store,
            s3.session_id,
            &mock_cost,
            &mock_endpoint(),
            "gpt-5.4",
            "Cost test",
            &policy,
            &sandbox,
            &ks,
            &AgentBudget {
                max_tokens: 500_000,
                max_cost_usd: 0.01,
                ..AgentBudget::default()
            },
            None,
            None,
            None,
        )
        .await?;
    assert!(matches!(
        out_cost,
        AgentTurnOutcome::BudgetExceeded {
            limit_hit: axion_services::agent::BudgetLimitHit {
                kind: BudgetLimitKind::Cost,
                ..
            },
            ..
        }
    ));

    // 4. Time budget exceeded.
    let s4 = SessionService::create_session(
        &store,
        None,
        "Time Budget",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let mock_time = DeterministicMockProvider::with_turns(vec![
        DeterministicMockProvider::standard_tool_call_turn(
            "fs_read",
            r#"{"path":"a.txt"}"#,
            "Slow",
        ),
        scripted_text_turn("never reached", 10, 10),
    ]);
    let out_time = runtime
        .run_turn_with_mock(
            &store,
            s4.session_id,
            &mock_time,
            &mock_endpoint(),
            "gpt-5.4",
            "Time test",
            &policy,
            &sandbox,
            &ks,
            &AgentBudget {
                max_duration_ms: 15,
                ..AgentBudget::default()
            },
            None,
            None,
            Some(Duration::from_millis(10)),
        )
        .await?;
    assert!(matches!(
        out_time,
        AgentTurnOutcome::BudgetExceeded {
            limit_hit: axion_services::agent::BudgetLimitHit {
                kind: BudgetLimitKind::Time,
                ..
            },
            ..
        }
    ));

    // 5. REQ-006-04 §8 fallback: unavailable budget accounting applies conservative step cap.
    let s5 = SessionService::create_session(
        &store,
        None,
        "Fallback Budget",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let turns: Vec<ScriptedTurn> = (0..(CONSERVATIVE_FALLBACK_MAX_STEPS + 2))
        .map(|i| {
            DeterministicMockProvider::standard_tool_call_turn(
                "fs_read",
                r#"{"path":"a.txt"}"#,
                &format!("Loop {i}"),
            )
        })
        .collect();
    let mock_fallback = DeterministicMockProvider::with_turns(turns);
    let out_fb = runtime
        .run_turn_with_mock(
            &store,
            s5.session_id,
            &mock_fallback,
            &mock_endpoint(),
            "gpt-5.4",
            "Fallback test",
            &policy,
            &sandbox,
            &ks,
            &AgentBudget {
                max_steps: 50,
                budget_accounting_available: false,
                ..AgentBudget::default()
            },
            None,
            None,
            None,
        )
        .await?;
    assert!(matches!(
        out_fb,
        AgentTurnOutcome::BudgetExceeded {
            limit_hit: axion_services::agent::BudgetLimitHit {
                kind: BudgetLimitKind::ConservativeFallbackSteps,
                ..
            },
            ..
        }
    ));

    Ok(())
}

#[tokio::test]
async fn tst_006_05_recorded_session_replays_deterministically_with_mock()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let ws1 = dir.path().join("ws1");
    let ws2 = dir.path().join("ws2");
    std::fs::create_dir_all(&ws1)?;
    std::fs::create_dir_all(&ws2)?;
    std::fs::write(ws1.join("app.txt"), "hello world")?;
    std::fs::write(ws2.join("app.txt"), "hello world")?;

    let store = AxionStore::open_and_migrate(dir.path().join("f006-05.redb"))?;
    let s_orig = SessionService::create_session(
        &store,
        None,
        "Original Recording",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;

    let runtime = AgentRuntime::default();
    let policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    let ks = KillSwitchCoordinator::default();
    ks.arm();

    let script = || {
        vec![
            DeterministicMockProvider::standard_tool_call_turn(
                "fs_read",
                r#"{"path":"app.txt"}"#,
                "Reading app.txt.",
            ),
            DeterministicMockProvider::standard_tool_call_turn(
                "fs_edit",
                r#"{"path":"app.txt","old_text":"world","new_text":"axion"}"#,
                "Editing app.txt.",
            ),
            scripted_text_turn("Replay-verified edit complete.", 80, 24),
        ]
    };

    let sb1 = SandboxedExecutor::new(SandboxPolicy::new(ws1, EgressAllowlist::default()));
    let mock1 = DeterministicMockProvider::with_turns(script());
    let _ = runtime
        .run_turn_with_mock(
            &store,
            s_orig.session_id,
            &mock1,
            &mock_endpoint(),
            "gpt-5.4",
            "Read and update app.txt",
            &policy,
            &sb1,
            &ks,
            &AgentBudget::default(),
            None,
            None,
            None,
        )
        .await?;

    let fixture =
        AgentRuntime::record_session_fixture(&store, s_orig.session_id, "Read and update app.txt")?;
    assert!(fixture.canonical_events.len() >= 6);

    // Replay into a brand-new session and workspace -> byte-identical canonical event sequence (`AC-006-05`).
    let s_replay = SessionService::create_session(
        &store,
        None,
        "Deterministic Replay",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let sb2 = SandboxedExecutor::new(SandboxPolicy::new(ws2.clone(), EgressAllowlist::default()));
    let report = runtime
        .replay_and_verify(
            &store,
            s_replay.session_id,
            &fixture,
            script(),
            &mock_endpoint(),
            "gpt-5.4",
            &policy,
            &sb2,
            &ks,
            &AgentBudget::default(),
        )
        .await?;
    assert!(
        report.deterministic,
        "expected identical replay: {report:?}"
    );
    assert_eq!(report.expected_event_count, report.replayed_event_count);

    // REQ-006-05 §8 fallback: non-deterministic divergence quarantines artifact & reports index.
    let ws3 = dir.path().join("ws3");
    std::fs::create_dir_all(&ws3)?;
    std::fs::write(ws3.join("app.txt"), "hello world")?;
    let s_div = SessionService::create_session(
        &store,
        None,
        "Divergent Replay",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let sb3 = SandboxedExecutor::new(SandboxPolicy::new(ws3, EgressAllowlist::default()));
    let div_report = runtime
        .replay_and_verify(
            &store,
            s_div.session_id,
            &fixture,
            vec![scripted_text_turn("Diverged output!", 10, 5)],
            &mock_endpoint(),
            "gpt-5.4",
            &policy,
            &sb3,
            &ks,
            &AgentBudget::default(),
        )
        .await?;
    assert!(!div_report.deterministic);
    assert!(div_report.divergence_index.is_some());
    assert!(div_report.quarantine_artifact_hash.is_some());

    Ok(())
}

#[test]
fn tst_006_06_long_session_compaction_bounded_memory_drops_below_budget()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let workspace = dir.path().join("ws");
    std::fs::create_dir_all(&workspace)?;
    std::fs::write(workspace.join("README.md"), "# AXION Core Invariants\n")?;

    let store = AxionStore::open_and_migrate(dir.path().join("f006-06.redb"))?;
    let mut session = SessionService::create_session(
        &store,
        None,
        "Long 600-Event Session",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    session.l1_tokens_budget = 1_200;
    store.upsert_session(&session)?;

    // Pin context & resolve `@README.md`.
    ContextVirtualizer::pin_context_item(
        &store,
        session.session_id,
        PinnedContextItem {
            pin_id: "long-pin-1".into(),
            kind: PinnedContextKind::ManualPin,
            label: "CRITICAL-PIN".into(),
            content: "Preserve zero-unsafe architecture invariant".into(),
            token_estimate: 10,
        },
    )?;
    let _ = ContextVirtualizer::resolve_and_pin_mentions(
        &store,
        session.session_id,
        &workspace,
        "Reference @README.md throughout",
        None,
    )?;

    // Append 600 events (~15,000 tokens, > 12x budget).
    let batch: Vec<EpisodicEventRecord> = (0..600)
        .map(|i| EpisodicEventRecord {
            session_id: session.session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: format!("Long turn {i:04}: {}", "analysis payload ".repeat(6)),
                attachments: Vec::new(),
            },
            token_estimate: 25,
            git_ref: None,
            artifact_path: None,
        })
        .collect();
    store.append_events_batch(&batch)?;

    let cv = ContextVirtualizer::default();
    let report = cv.compact_to_budget(
        &store,
        &DeterministicStructuralSummarizer,
        session.session_id,
        "System",
        4,
    )?;
    println!("TST-006-06 long compaction report: {report:?}");

    // Verify bounded compaction memory (`NFR-006-03`) & token count drops below budget (`AC-006-06`).
    assert!(report.max_batch_events_loaded <= MAX_COMPACT_BATCH_EVENTS);
    assert!(report.tokens_before > 10_000);
    assert!(
        report.tokens_after <= report.tokens_budget,
        "expected tokens_after ({}) <= budget ({})",
        report.tokens_after,
        report.tokens_budget
    );
    assert!(report.generations_executed >= 2);

    // Pinned context and resolved `@README.md` MUST survive intact!
    let assembled = cv.assemble_l1(&store, session.session_id, "System", &[], &[])?;
    assert!(
        assembled
            .system_prompt
            .contains("Preserve zero-unsafe architecture invariant")
    );
    assert!(assembled.system_prompt.contains("@README.md"));
    assert!(assembled.system_prompt.contains("AXION Core Invariants"));

    // Verify approval rule compilation still cleanly linked across tests.
    let mut policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    policy.add_rule(PermissionRule {
        rule_id: "ask-edit".into(),
        tool_name: "fs_edit".into(),
        decision: RuleDecision::Ask,
        scope: RuleScope::PathGlob("src/**".into()),
        always_allow: false,
        reason: "Review source edits".into(),
    });
    assert_eq!(policy.rules().len(), 1);

    Ok(())
}
