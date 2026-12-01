//! Cross-Crate End-to-End Integration & Soak Suite (`T026`).
//!
//! Validates:
//! 1. Synthetic `100,000+ LOC` workspace indexing + 200-turn continuous Zero-Reset session
//!    producing `>= 3` `StateCheckpoint` generations with verified `blake3` hashes intact.
//! 2. Injected mid-DAG crash recovery via persistent `redb::Savepoint` in `< 500ms`.
//! 3. All 5 Runtime Engines wired cleanly alongside Hyper-Harness invariants.

use axion_codegraph::CodeGraphEngine;
use axion_runtime_browser::BrowserBackend;
use axion_runtime_browser::compositor::{BrowserSurfaceController, DisplayEnvironment};
use axion_runtime_desktop::safety::HardwareKillSwitch;
use axion_runtime_mobile::android::default_android_toolchain_root;
use axion_runtime_office::publishing::{VisualCritiqueVerdict, enforce_visual_critique_gate};
use axion_services::context::{
    CompactionState, ContextVirtualizer, DeterministicStructuralSummarizer,
};
use axion_services::dag::{DagNodeSpec, DagPlanSpec, DurableDagRunner, PrepareNodeOutcome};
use axion_services::ipc::SessionService;
use axion_services::permissions::ActionCategory;
use axion_storage::schema::{
    AgentRole, DagNodeStatus, EpisodicEventKind, EpisodicEventRecord, ExecutionMode, PermissionTier,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use std::collections::BTreeMap;
use std::fs;
use std::time::Instant;
use tempfile::tempdir;

#[test]
fn e2e_soak_100k_loc_200_turns_zero_reset_and_crash_savepoint_recovery()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("soak.redb"))?;

    // 1. Generate synthetic 100,000+ LOC enterprise Rust workspace (100 files x ~1,020 lines).
    let ws_root = dir.path().join("enterprise_100k");
    fs::create_dir_all(ws_root.join("src"))?;
    let mut total_loc = 0usize;
    let mut tracked_hashes = BTreeMap::new();

    for file_idx in 0..100usize {
        let mut src = String::with_capacity(28_000);
        src.push_str(&format!(
            "pub fn service_entry_{file_idx}(v: i64) -> i64 {{\n    helper_{file_idx}_0(v)\n}}\n"
        ));
        for fn_idx in 0..203usize {
            src.push_str(&format!(
                "pub fn helper_{file_idx}_{fn_idx}(x: i64) -> i64 {{\n    let a = x + {fn_idx};\n    let b = a * 2;\n    b - {file_idx}\n}}\n"
            ));
        }
        total_loc += src.lines().count();
        let rel = format!("src/mod_{file_idx:03}.rs");
        fs::write(ws_root.join(&rel), &src)?;
        if file_idx < 5 {
            tracked_hashes.insert(rel, *blake3::hash(src.as_bytes()).as_bytes());
        }
    }
    assert!(
        total_loc >= 100_000,
        "expected >= 100,000 synthetic LOC, generated {total_loc}"
    );

    let ws_id = next_ulid_bytes();
    let idx_stats = CodeGraphEngine::index_workspace(&store, ws_id, &ws_root, true)?;
    assert_eq!(idx_stats.files_scanned, 100);
    assert!(idx_stats.symbol_count >= 20_000);

    let slice =
        CodeGraphEngine::get_symbol_slice(&store, ws_id, &ws_root, "service_entry_42", 1024)?;
    assert_eq!(slice.len(), 1);
    assert_eq!(slice[0].relative_path, "src/mod_042.rs");

    // 2. Drive 200-turn continuous Zero-Reset session triggering >= 3 StateCheckpoint generations.
    let mut session = SessionService::create_session(
        &store,
        Some(ws_id),
        "100k-LOC 200-Turn Continuous Soak",
        ExecutionMode::AgentTeam,
        PermissionTier::WorkspaceWrite,
        "anthropic",
        "claude-sonnet-4-5",
    )?;
    session.l1_tokens_budget = 4_000;
    store.upsert_session(&session)?;

    let virtualizer = ContextVirtualizer::default();
    let summarizer = DeterministicStructuralSummarizer;
    let mut compactions = 0u32;

    for turn in 1..=200u32 {
        store.append_event(EpisodicEventRecord {
            session_id: session.session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: format!(
                    "Turn #{turn}/200: inspect service_entry_{} and verify invariants",
                    turn % 100
                ),
                attachments: vec![],
            },
            token_estimate: 100,
            git_ref: None,
            artifact_path: None,
        })?;

        let assembled =
            virtualizer.assemble_l1(&store, session.session_id, "AXION Hyper-Harness", &[], &[])?;
        if matches!(
            assembled.health.state,
            CompactionState::CompactingAsync | CompactionState::HardCompacting
        ) {
            let _cp = virtualizer.compact_session_now(
                &store,
                &summarizer,
                session.session_id,
                tracked_hashes.clone(),
                vec![slice[0].symbol_name.clone()],
                vec!["INV-002".into(), "INV-003".into(), "INV-012".into()],
                vec!["T026".into()],
                4,
            )?;
            compactions += 1;
        }
    }

    assert!(
        compactions >= 3,
        "expected >= 3 StateCheckpoint rotations across 200 turns, got {compactions}"
    );
    let final_cp = store
        .latest_state_checkpoint(session.session_id)?
        .ok_or("missing final checkpoint")?;
    assert_eq!(final_cp.generation, compactions);
    for (path, expected_hash) in &tracked_hashes {
        assert_eq!(final_cp.verified_file_hashes.get(path), Some(expected_hash));
    }
    // Zero L2 events lost across all 200 turns + compaction markers.
    let all_l2 = store.list_events(session.session_id, 0, usize::MAX)?;
    assert_eq!(
        all_l2.len(),
        200 + usize::try_from(compactions).unwrap_or(0)
    );

    // 3. Injected mid-DAG crash recovery via persistent redb::Savepoint in < 500ms.
    let plan = DagPlanSpec {
        goal: "Mid-DAG crash recovery".to_string(),
        nodes: vec![DagNodeSpec {
            node_id: "node-1".to_string(),
            title: "Critical Mutation".to_string(),
            assigned_role: AgentRole::Implementer,
            depends_on: vec![],
            verify_cmd: None,
            max_attempts: 3,
        }],
    };
    let run = DurableDagRunner::create_run(&store, session.session_id, Some(ws_id), &plan)?;
    let prep = DurableDagRunner::prepare_node_execution(
        &store,
        session.session_id,
        run.run_id,
        "node-1",
        PermissionTier::WorkspaceWrite,
        ActionCategory::WriteWorkspace,
        None,
        None,
        None,
    )?;
    assert!(matches!(prep, PrepareNodeOutcome::Running { .. }));

    let crash_start = Instant::now();
    let recovered = DurableDagRunner::recover_interrupted_run(&store, run.run_id)?;
    let recovery_ms = crash_start.elapsed().as_millis();
    assert!(
        recovery_ms < 500,
        "crash recovery exceeded 500ms: {recovery_ms}ms"
    );
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].status, DagNodeStatus::Ready);

    // 4. Cross-engine smoke integration checks (ADR-0010 primary ChromiumCdp + Wayland CefOsr fallback).
    let browser = BrowserSurfaceController::new(DisplayEnvironment::LinuxWayland, false);
    assert_eq!(browser.backend(), BrowserBackend::ChromiumCdp);
    let browser_fallback = BrowserSurfaceController::with_cdp_availability(
        DisplayEnvironment::LinuxWayland,
        false,
        false,
    );
    assert_eq!(browser_fallback.backend(), BrowserBackend::CefOsr);
    assert!(default_android_toolchain_root().ends_with(".axion/toolchains/android"));
    let ks = HardwareKillSwitch::default();
    ks.arm();
    assert!(ks.trigger_abort(&store, Some(session.session_id), "soak test")? < 100);
    enforce_visual_critique_gate(&VisualCritiqueVerdict {
        artifact_path: "paper.pdf".into(),
        pages_inspected: 6,
        passed: true,
        issues: vec![],
    })?;
    Ok(())
}
