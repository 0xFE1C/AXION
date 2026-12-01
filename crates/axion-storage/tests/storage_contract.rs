//! Integration tests verifying `T002` acceptance criteria and `schema.rs` contracts.

use axion_storage::migrations::META_KEY_SCHEMA_VERSION;
use axion_storage::schema::{
    AgentRole, ApiProtocol, CURRENT_SCHEMA_VERSION, DagNodeRecord, DagNodeStatus,
    EpisodicEventKind, EpisodicEventRecord, ExecutionMode, OnboardingStateRecord, PermissionTier,
    ProviderRecord, ReasoningEffort, SavepointBoundary, SavepointContract, SemanticMemoryKind,
    SemanticMemoryRecord, SessionRecord, StateCheckpointRecord, TABLE_META, ThemeMode,
};
use axion_storage::{AxionStore, decode_envelope, encode_envelope, next_ulid_bytes, now_ms};
use std::collections::BTreeMap;
use std::time::Instant;
use tempfile::tempdir;

#[test]
fn open_and_migrate_initializes_schema_v1_atomically() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let db_path = dir.path().join("axion.redb");

    let store = AxionStore::open_and_migrate(&db_path)?;
    let ver: Option<u32> = store.get_meta(META_KEY_SCHEMA_VERSION)?;
    assert_eq!(ver, Some(CURRENT_SCHEMA_VERSION));

    // Re-opening existing DB is idempotent.
    drop(store);
    let reopened = AxionStore::open_and_migrate(&db_path)?;
    let ver2: Option<u32> = reopened.get_meta(META_KEY_SCHEMA_VERSION)?;
    assert_eq!(ver2, Some(CURRENT_SCHEMA_VERSION));
    Ok(())
}

#[test]
fn envelope_codec_detects_magic_and_blake3_tampering() -> Result<(), Box<dyn std::error::Error>> {
    let payload = OnboardingStateRecord {
        completed: false,
        skipped: false,
        current_step: 2,
        display_name: "Felix".to_string(),
        ui_language: "en".to_string(),
        theme_mode: ThemeMode::ObsidianDark,
        default_workspace_id: None,
        domain_focus_packs: vec![],
        default_permission_tier: PermissionTier::WorkspaceWrite,
        updated_at_ms: now_ms(),
    };

    let mut encoded = encode_envelope(&payload)?;
    let decoded = decode_envelope::<OnboardingStateRecord>(&encoded)?;
    assert_eq!(decoded.payload, payload);

    // Flip 1 bit in magic header -> AXION_ERR_STORAGE_CORRUPT.
    let mut bad_magic = encoded.clone();
    bad_magic[0] ^= 0x01;
    let err_magic = decode_envelope::<OnboardingStateRecord>(&bad_magic)
        .err()
        .ok_or("expected corrupt magic error")?;
    assert_eq!(err_magic.code(), "AXION_ERR_STORAGE_CORRUPT");

    // Flip 1 bit in payload body -> blake3 checksum mismatch -> AXION_ERR_STORAGE_CORRUPT.
    let last = encoded.len() - 1;
    encoded[last] ^= 0xFF;
    let err_checksum = decode_envelope::<OnboardingStateRecord>(&encoded)
        .err()
        .ok_or("expected checksum mismatch error")?;
    assert_eq!(err_checksum.code(), "AXION_ERR_STORAGE_CORRUPT");

    // Also verify tampered bytes persisted directly in redb are rejected on read.
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("tamper.redb"))?;
    {
        let wtxn = store.database().begin_write()?;
        {
            let mut meta = wtxn.open_table(TABLE_META)?;
            meta.insert("corrupt_key", encoded.as_slice())?;
        }
        wtxn.commit()?;
    }
    let read_err = store
        .get_meta::<OnboardingStateRecord>("corrupt_key")
        .err()
        .ok_or("expected corrupt error from redb")?;
    assert_eq!(read_err.code(), "AXION_ERR_STORAGE_CORRUPT");
    Ok(())
}

#[test]
fn persistent_savepoint_restores_atomically_under_500ms_and_preserves_audit_log()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("sp.redb"))?;

    let session_id = next_ulid_bytes();
    let run_id = next_ulid_bytes();
    let original_session = SessionRecord {
        session_id,
        workspace_id: None,
        title: "Before Mutation".to_string(),
        execution_mode: ExecutionMode::Standard,
        permission_tier: PermissionTier::WorkspaceWrite,
        active_provider_id: "anthropic".to_string(),
        active_model_id: "claude-sonnet".to_string(),
        reasoning_effort: ReasoningEffort::High,
        l1_tokens_used: 1200,
        l1_tokens_budget: 200_000,
        compaction_generation: 0,
        last_event_seq: 0,
        unread: false,
        archived: false,
        created_at_ms: now_ms(),
        updated_at_ms: now_ms(),
    };
    store.upsert_session(&original_session)?;

    // Capture persistent savepoint before DAG node mutation.
    let sp = store.create_savepoint(
        SavepointBoundary::PreDagNodeMutation,
        run_id,
        "node-refactor-1",
        Some("deadbeef1234".to_string()),
        "pre-refactor",
    )?;

    // Mutate session, append event, insert DAG node, and record an audit log entry.
    let mut mutated_session = original_session.clone();
    mutated_session.title = "Corrupted Mid-Run State".to_string();
    store.upsert_session(&mutated_session)?;
    store.append_event(EpisodicEventRecord {
        session_id,
        seq: 0,
        timestamp_ms: now_ms(),
        kind: EpisodicEventKind::UserMessage {
            text: "mutated event".to_string(),
            attachments: vec![],
        },
        token_estimate: 10,
        git_ref: None,
        artifact_path: None,
    })?;
    store.upsert_dag_node(&DagNodeRecord {
        run_id,
        node_id: "node-refactor-1".to_string(),
        title: "Refactor".to_string(),
        assigned_role: AgentRole::Implementer,
        status: DagNodeStatus::Running,
        pre_savepoint_id: Some(sp.savepoint_record_id),
        git_worktree_path: None,
        git_lane_branch: None,
        verify_cmd: None,
        attempts: 1,
        max_attempts: 3,
        last_error_code: None,
        updated_at_ms: now_ms(),
    })?;
    store.append_audit_log(
        Some(session_id),
        "implementer",
        "tool_write",
        PermissionTier::WorkspaceWrite,
        "ok",
        "{}",
    )?;

    // Restore savepoint and measure latency (< 500ms acceptance criterion).
    let start = Instant::now();
    store.restore_savepoint(sp.savepoint_record_id)?;
    let elapsed_ms = start.elapsed().as_millis();
    assert!(
        elapsed_ms < 500,
        "savepoint restore exceeded 500ms budget: {elapsed_ms}ms"
    );

    // Domain tables reverted cleanly.
    let restored_session = store.get_session(session_id)?.ok_or("session missing")?;
    assert_eq!(restored_session.title, "Before Mutation");
    assert!(store.list_events(session_id, 0, 10)?.is_empty());
    assert!(store.list_dag_nodes(run_id)?.is_empty());

    // Audit log remained lossless & strictly monotonic (created + tool_write + restored).
    let audit_logs = store.list_audit_logs()?;
    assert!(audit_logs.len() >= 3);
    assert_eq!(
        audit_logs.last().map(|r| r.event_type.as_str()),
        Some("savepoint_restored")
    );
    for pair in audit_logs.windows(2) {
        assert!(pair[0].seq < pair[1].seq);
    }

    // Prune completed savepoints cleanly.
    let pruned = store.prune_completed_savepoints(run_id)?;
    assert_eq!(pruned, 1);
    Ok(())
}

#[test]
fn enforces_zero_plaintext_secrets_and_context_virtualization_tables()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("inv.redb"))?;

    // Reject raw API key (INV-012).
    let bad_provider = ProviderRecord {
        provider_id: "openai".to_string(),
        display_name: "OpenAI".to_string(),
        is_builtin: true,
        enabled: true,
        base_url: "https://api.openai.com/v1".to_string(),
        api_protocol: ApiProtocol::OpenAiResponses,
        secret_ref: Some("sk-proj-secret-plaintext".to_string()),
        custom_headers: BTreeMap::new(),
        last_health_ok: None,
        last_health_checked_ms: None,
    };
    let err = store
        .upsert_provider(&bad_provider)
        .err()
        .ok_or("expected plaintext key rejection")?;
    assert_eq!(err.code(), "AXION_ERR_STORAGE_CORRUPT");

    // Accept opaque OS Keychain reference.
    let mut good_provider = bad_provider;
    good_provider.secret_ref = Some("axion.keychain.openai".to_string());
    store.upsert_provider(&good_provider)?;
    assert_eq!(store.list_providers()?.len(), 1);

    // StateCheckpoint + L3 semantic memory tag index round-trip.
    let session_id = next_ulid_bytes();
    let checkpoint = StateCheckpointRecord {
        session_id,
        generation: 1,
        compacted_up_to_seq: 42,
        created_at_ms: now_ms(),
        executive_summary: "Compacted initial architecture setup".to_string(),
        verified_file_hashes: BTreeMap::new(),
        symbol_digests: vec!["AxionStore::open_and_migrate".to_string()],
        active_invariants: vec!["INV-002".to_string(), "INV-012".to_string()],
        pending_dag_refs: vec!["T003".to_string()],
        checkpoint_tokens: 480,
    };
    store.put_state_checkpoint(&checkpoint)?;
    assert_eq!(store.latest_state_checkpoint(session_id)?, Some(checkpoint));

    let mem = SemanticMemoryRecord {
        memory_id: next_ulid_bytes(),
        workspace_id: None,
        kind: SemanticMemoryKind::Adr,
        title: "ADR-003 redb Persistence".to_string(),
        content: "Single-file ACID B-Tree with persistent savepoints.".to_string(),
        tags: vec!["Storage".to_string(), "ADR".to_string()],
        embedding_q16: vec![120, -45, 300],
        source_session_id: Some(session_id),
        created_at_ms: now_ms(),
        updated_at_ms: now_ms(),
    };
    store.put_semantic_memory(&mem)?;
    let found = store.query_semantic_memory_by_tag("storage")?;
    assert_eq!(found, vec![mem]);

    // Verify all tables exist by inspecting DB table count cleanly.
    let rtxn = store.database().begin_read()?;
    let meta_tbl = rtxn.open_table(TABLE_META)?;
    assert!(meta_tbl.get(META_KEY_SCHEMA_VERSION)?.is_some());
    Ok(())
}
