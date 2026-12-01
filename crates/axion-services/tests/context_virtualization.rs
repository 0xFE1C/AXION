//! Integration tests for `T011`: 4-Tier OS-Style Context Virtualization &
//! Async Parallel Compactor (`INV-002`, `INV-003`).

use axion_services::context::{
    CompactionState, ContextVirtualizer, DeterministicStructuralSummarizer,
};
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, ExecutionMode, PermissionTier, ReasoningEffort,
    SessionRecord,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use std::collections::BTreeMap;
use std::sync::Arc;
use tempfile::tempdir;

#[tokio::test]
async fn context_virtualization_compacts_at_65_percent_and_rotates_l1_without_resetting_l2()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("ctx.redb"))?;

    let session_id = next_ulid_bytes();
    store.upsert_session(&SessionRecord {
        session_id,
        workspace_id: None,
        title: "Enterprise 100k LOC Refactor".to_string(),
        execution_mode: ExecutionMode::Standard,
        permission_tier: PermissionTier::WorkspaceWrite,
        active_provider_id: "anthropic".to_string(),
        active_model_id: "claude-sonnet-4-5".to_string(),
        reasoning_effort: ReasoningEffort::High,
        l1_tokens_used: 0,
        l1_tokens_budget: 1_000, // Small test window to cross 65% deterministically.
        compaction_generation: 0,
        last_event_seq: 0,
        unread: false,
        archived: false,
        created_at_ms: now_ms(),
        updated_at_ms: now_ms(),
    })?;

    // Push 10 episodic turns totaling 700 tokens (70% >= 65% soft compaction threshold).
    for i in 1..=10u32 {
        store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: format!("Turn #{i}: refactor module and check invariants"),
                attachments: vec![],
            },
            token_estimate: 70,
            git_ref: None,
            artifact_path: None,
        })?;
    }

    let virtualizer = ContextVirtualizer::default();
    let before = virtualizer.assemble_l1(
        &store,
        session_id,
        "You are AXION.",
        &["Slice: AxionStore::open_and_migrate".to_string()],
        &["Skill: rust-sdd".to_string()],
    )?;
    assert!(before.health.usage_percent >= 65);
    assert_eq!(before.health.state, CompactionState::CompactingAsync);
    assert_eq!(before.health.compaction_generation, 0);
    assert_eq!(before.messages.len(), 10);

    // Spawn async background parallel compactor preserving verified blake3 file hashes & invariants.
    let mut verified_hashes = BTreeMap::new();
    let file_hash = *blake3::hash(b"fn verified() {}").as_bytes();
    verified_hashes.insert("crates/axion-storage/src/store.rs".to_string(), file_hash);

    let summarizer = Arc::new(DeterministicStructuralSummarizer);
    let handle = virtualizer
        .spawn_background_compaction(
            store.clone(),
            summarizer,
            session_id,
            verified_hashes,
            vec!["AxionStore::open_and_migrate".to_string()],
            vec!["INV-002".to_string(), "INV-012".to_string()],
            vec!["T012".to_string()],
            2, // Keep last 2 recent turns hot in L1 tail.
        )
        .ok_or("compactor failed to spawn")?;

    let checkpoint = handle.await??;
    assert_eq!(checkpoint.generation, 1);
    assert_eq!(checkpoint.compacted_up_to_seq, 8);
    assert_eq!(
        checkpoint
            .verified_file_hashes
            .get("crates/axion-storage/src/store.rs"),
        Some(&file_hash)
    );
    assert!(
        checkpoint
            .active_invariants
            .contains(&"INV-002".to_string())
    );
    assert_eq!(checkpoint.pending_dag_refs, vec!["T012".to_string()]);

    // Re-assemble L1: seamlessly rotated onto Gen #1 checkpoint + 2 hot tail messages,
    // while L2 retains ALL 10 original turns + 1 compaction marker (ZERO reset!).
    let after = virtualizer.assemble_l1(&store, session_id, "You are AXION.", &[], &[])?;
    assert_eq!(after.health.compaction_generation, 1);
    assert_eq!(after.health.state, CompactionState::Healthy);
    assert!(after.health.usage_percent < 65);
    assert_eq!(after.messages.len(), 3); // 1 checkpoint + 2 recent tail messages
    assert_eq!(after.health.l2_event_count, 11); // 10 turns + 1 CompactionMarker (0 deleted!)
    Ok(())
}
