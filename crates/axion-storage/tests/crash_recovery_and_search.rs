//! S-07 & Feature 003 acceptance suite (`M0-07`, `AC-003-01`..`AC-003-06`, `NFR-003-01`..`04`).
//!
//! Verifies:
//! - Backup-before-migration, schema version recording, failed-migration rollback, and backup-failure abort (`TST-003-01`)
//! - Corrupt event segment quarantine & materialized view rebuild (`TST-003-02`)
//! - Content-addressed artifact deduplication (`TST-003-03`)
//! - 100,000-message cross-session search latency p95 < 200 ms + linear-scan fallback (`TST-003-04`)
//! - Versioned JSON session export/import round-trip & schema guard (`TST-003-05`)
//! - Real OS process forced-kill (`Child::kill()`) crash recovery matrix across 5 commit points (`TST-003-06`)

use axion_storage::migrations::{META_KEY_LAST_MIGRATION_BACKUP, META_KEY_SCHEMA_VERSION};
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, ExecutionMode, IDX_EVENT_SEARCH, IdBytes,
    MigrationStep, PermissionTier, ReasoningEffort, SessionRecord, TABLE_EVENTS, TABLE_META,
};
use axion_storage::{AxionStore, encode_envelope, next_ulid_bytes, now_ms};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;
use tempfile::tempdir;

struct SucceedingV1ToV2Migration;

impl MigrationStep for SucceedingV1ToV2Migration {
    fn source_version(&self) -> u32 {
        1
    }
    fn target_version(&self) -> u32 {
        2
    }
    fn description(&self) -> &'static str {
        "add v2 migration marker"
    }
    fn apply(&self, txn: &redb::WriteTransaction) -> Result<(), String> {
        let bytes = encode_envelope(&"migrated_v2".to_string()).map_err(|e| e.to_string())?;
        let mut meta = txn.open_table(TABLE_META).map_err(|e| e.to_string())?;
        meta.insert("v2_marker", bytes.as_slice())
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

struct FailingV1ToV2Migration;

impl MigrationStep for FailingV1ToV2Migration {
    fn source_version(&self) -> u32 {
        1
    }
    fn target_version(&self) -> u32 {
        2
    }
    fn description(&self) -> &'static str {
        "mutate meta then fail mid-migration"
    }
    fn apply(&self, txn: &redb::WriteTransaction) -> Result<(), String> {
        let bytes = encode_envelope(&"partial_corrupt".to_string()).map_err(|e| e.to_string())?;
        {
            let mut meta = txn.open_table(TABLE_META).map_err(|e| e.to_string())?;
            meta.insert("v2_partial", bytes.as_slice())
                .map_err(|e| e.to_string())?;
        }
        Err("simulated migration failure after partial write".to_string())
    }
}

fn sample_session(session_id: IdBytes, title: &str) -> SessionRecord {
    SessionRecord {
        session_id,
        workspace_id: None,
        title: title.to_string(),
        execution_mode: ExecutionMode::Standard,
        permission_tier: PermissionTier::WorkspaceWrite,
        active_provider_id: "openai".to_string(),
        active_model_id: "gpt-4o".to_string(),
        reasoning_effort: ReasoningEffort::Medium,
        l1_tokens_used: 0,
        l1_tokens_budget: 128_000,
        compaction_generation: 0,
        last_event_seq: 0,
        unread: false,
        archived: false,
        created_at_ms: now_ms(),
        updated_at_ms: now_ms(),
    }
}

#[test]
fn tst_003_01_migration_creates_backup_records_version_and_restores_on_failure()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let db_path = dir.path().join("profile.redb");

    // 1. Seed v1 database with user session data.
    let session_id = next_ulid_bytes();
    {
        let store = AxionStore::open_and_migrate(&db_path)?;
        store.upsert_session(&sample_session(session_id, "Pre-Migration Session"))?;
        assert_eq!(store.get_meta::<u32>(META_KEY_SCHEMA_VERSION)?, Some(1));
    }

    // 2. Blocked path (REQ-003-01): unwritable/nonexistent backup dir aborts migration without touching DB.
    let bad_backup_dir = dir.path().join("nonexistent-dir").join("nested");
    let steps_ok: Vec<Box<dyn MigrationStep>> = vec![Box::new(SucceedingV1ToV2Migration)];
    let abort_err =
        AxionStore::open_with_migrations_target(&db_path, 2, &steps_ok, Some(&bad_backup_dir))
            .err()
            .ok_or("expected backup-failure abort")?;
    assert_eq!(abort_err.code(), "AXION_ERR_STORAGE_MIGRATION");
    {
        let intact = AxionStore::open_and_migrate(&db_path)?;
        assert_eq!(intact.get_meta::<u32>(META_KEY_SCHEMA_VERSION)?, Some(1));
        assert_eq!(
            intact
                .get_session(session_id)?
                .ok_or("session lost after aborted backup")?
                .title,
            "Pre-Migration Session"
        );
    }

    // 3. Failing migration creates backup first, rolls back DB cleanly to v1, preserves original data.
    let steps_fail: Vec<Box<dyn MigrationStep>> = vec![Box::new(FailingV1ToV2Migration)];
    let fail_err = AxionStore::open_with_migrations_target(&db_path, 2, &steps_fail, None)
        .err()
        .ok_or("expected failing migration error")?;
    assert_eq!(fail_err.code(), "AXION_ERR_STORAGE_MIGRATION");
    assert!(
        fail_err.to_string().contains("backup preserved"),
        "expected backup path in failure message: {fail_err}"
    );
    {
        let rolled_back = AxionStore::open_and_migrate(&db_path)?;
        assert_eq!(
            rolled_back.get_meta::<u32>(META_KEY_SCHEMA_VERSION)?,
            Some(1)
        );
        assert_eq!(rolled_back.get_meta::<String>("v2_partial")?, None);
        assert_eq!(
            rolled_back
                .get_session(session_id)?
                .ok_or("session missing after rollback")?
                .title,
            "Pre-Migration Session"
        );
    }

    // 4. Succeeding migration v1 -> v2 creates synced backup file, updates schema_version to 2.
    let (migrated, report) = AxionStore::open_with_migrations_target(&db_path, 2, &steps_ok, None)?;
    assert_eq!(report.from_version, Some(1));
    assert_eq!(report.to_version, 2);
    let backup_path = report
        .backup_path
        .ok_or("expected pre-migration backup file")?;
    assert!(
        backup_path.is_file(),
        "backup file missing on disk: {}",
        backup_path.display()
    );
    assert_eq!(migrated.get_meta::<u32>(META_KEY_SCHEMA_VERSION)?, Some(2));
    assert_eq!(
        migrated.get_meta::<String>("v2_marker")?,
        Some("migrated_v2".to_string())
    );
    assert!(
        migrated
            .get_meta::<String>(META_KEY_LAST_MIGRATION_BACKUP)?
            .is_some()
    );

    // Verify the backup file itself opens cleanly as intact v1 database!
    drop(migrated);
    let backup_store = AxionStore::open_and_migrate(&backup_path)?;
    assert_eq!(
        backup_store.get_meta::<u32>(META_KEY_SCHEMA_VERSION)?,
        Some(1)
    );
    assert_eq!(
        backup_store
            .get_session(session_id)?
            .ok_or("session missing in backup")?
            .title,
        "Pre-Migration Session"
    );

    Ok(())
}

#[test]
fn tst_003_02_corrupt_segment_quarantine_and_view_rebuild() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("quarantine.redb"))?;
    let session_id = next_ulid_bytes();
    store.upsert_session(&sample_session(session_id, "Quarantine Test"))?;

    for i in 1..=5 {
        store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: format!("Committed turn #{i}"),
                attachments: vec![],
            },
            token_estimate: 12,
            git_ref: None,
            artifact_path: None,
        })?;
    }

    // Corrupt event seq=3 directly in redb to simulate on-disk bit rot.
    {
        let wtxn = store.database().begin_write()?;
        {
            let mut tbl = wtxn.open_table(TABLE_EVENTS)?;
            tbl.insert((session_id, 3u64), b"CORRUPTED_SEGMENT_PAYLOAD".as_slice())?;
        }
        wtxn.commit()?;
    }

    let report = store.rebuild_session_views_with_quarantine(session_id)?;
    assert_eq!(report.intact_events, 4);
    assert_eq!(report.rebuilt_views, 4);
    assert_eq!(report.quarantined_segments.len(), 1);
    assert_eq!(report.quarantined_segments[0].seq, 3);
    assert_eq!(
        report.quarantined_segments[0].error_code,
        "AXION_ERR_STORAGE_CORRUPT"
    );

    let views = store.list_message_views(session_id)?;
    assert_eq!(views.len(), 4);
    let seqs: Vec<u64> = views.iter().map(|v| v.seq).collect();
    assert_eq!(seqs, vec![1, 2, 4, 5]);
    println!(
        "TST-003-02 quarantine report: intact={} rebuilt={} quarantined={:?}",
        report.intact_events, report.rebuilt_views, report.quarantined_segments
    );
    Ok(())
}

#[test]
fn tst_003_03_content_addressed_artifact_deduplication() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("artifacts.redb"))?;
    let blobs_dir = dir.path().join("blobs");

    let payload = b"AXION deterministic content-addressed artifact bytes 0123456789".repeat(64);
    let rec1 = store.put_artifact(&blobs_dir, &payload, "application/octet-stream")?;
    let rec2 = store.put_artifact(&blobs_dir, &payload, "application/octet-stream")?;

    assert_eq!(rec1.hash, rec2.hash);
    assert_eq!(rec1.relative_path, rec2.relative_path);

    let blob_files: Vec<_> = std::fs::read_dir(&blobs_dir)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .collect();
    assert_eq!(
        blob_files.len(),
        1,
        "identical bytes must reuse a single deduplicated blob file"
    );

    let (loaded, bytes) = store
        .get_artifact_bytes(&blobs_dir, rec1.hash)?
        .ok_or("artifact missing from index")?;
    assert_eq!(loaded.hash_hex, rec1.hash_hex);
    assert_eq!(bytes, payload);
    Ok(())
}

#[test]
fn tst_003_04_search_100k_messages_under_200ms_p95() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("search100k.redb"))?;

    // Populate 100,000 messages across 100 sessions in 20 batches of 5,000 events.
    let ingest_start = Instant::now();
    let sessions: Vec<IdBytes> = (0..100).map(|_| next_ulid_bytes()).collect();
    let topics = [
        "kubernetes",
        "postgresql",
        "typescript",
        "webdriver",
        "sandboxing",
        "compaction",
        "keychain",
        "telemetry",
        "virtualized",
        "savepoint",
    ];
    let components = [
        "scheduler",
        "renderer",
        "gateway",
        "indexer",
        "worktree",
        "manifest",
        "snapshot",
        "protocol",
        "migrator",
        "verifier",
    ];

    let total_messages = 100_000usize;
    let batch_size = 5_000usize;
    let mut batch = Vec::with_capacity(batch_size);

    for i in 0..total_messages {
        let sid = sessions[i % sessions.len()];
        let topic = topics[i % topics.len()];
        let comp = components[(i / 10) % components.len()];
        let needle = if i % 10_000 == 777 {
            format!(" needle_marker_{}", i / 10_000)
        } else {
            String::new()
        };
        batch.push(EpisodicEventRecord {
            session_id: sid,
            seq: 0,
            timestamp_ms: i64::try_from(i).unwrap_or(0),
            kind: EpisodicEventKind::UserMessage {
                text: format!("msg_{i:06} {topic} {comp} batch_{}{needle}", i / 1000),
                attachments: vec![],
            },
            token_estimate: 10,
            git_ref: None,
            artifact_path: None,
        });
        if batch.len() == batch_size {
            store.append_events_batch(&batch)?;
            batch.clear();
        }
    }
    let ingest_ms = ingest_start.elapsed().as_millis();

    // Run 50 varied single-token and multi-token search queries and measure latency distribution.
    let mut queries = Vec::with_capacity(50);
    for k in 0..10 {
        queries.push(format!("needle_marker_{k}"));
        queries.push(format!("{} batch_{}", topics[k], k * 7));
        queries.push(format!("{} {} batch_{}", topics[k], components[k], k * 5));
        queries.push(format!("msg_{:06}", k * 9_999 + 42));
        queries.push(format!("{} {}", topics[k], components[(k + 3) % 10]));
    }

    let mut latencies_ms = Vec::with_capacity(queries.len());
    for q in &queries {
        let t0 = Instant::now();
        let outcome = store.search_messages(q, 25)?;
        let elapsed = t0.elapsed().as_secs_f64() * 1000.0;
        latencies_ms.push(elapsed);
        assert!(
            !outcome.used_linear_fallback,
            "indexed search unexpectedly fell back to linear scan for '{q}'"
        );
        assert!(
            !outcome.hits.is_empty(),
            "expected at least one hit for seeded query '{q}'"
        );
    }

    latencies_ms.sort_by(f64::total_cmp);
    let p50 = latencies_ms[latencies_ms.len() / 2];
    let p95 = latencies_ms[(latencies_ms.len() * 95) / 100];
    let p99 = latencies_ms[(latencies_ms.len() * 99) / 100];
    let max = latencies_ms.last().copied().unwrap_or(0.0);

    println!(
        "TST-003-04 S-07 100k-message search: ingest_ms={ingest_ms} queries={} p50={p50:.2}ms p95={p95:.2}ms p99={p99:.2}ms max={max:.2}ms (budget p95 < 200ms)",
        queries.len()
    );
    assert!(
        p95 < 200.0,
        "100k-message search p95 {p95:.2}ms exceeded 200ms budget (NFR-003-01)"
    );

    // Verify REQ-003-04 blocked path: clearing search index falls back cleanly to linear scan with warning.
    let small_store = AxionStore::open_and_migrate(dir.path().join("fallback.redb"))?;
    let sid = next_ulid_bytes();
    small_store.append_event(EpisodicEventRecord {
        session_id: sid,
        seq: 0,
        timestamp_ms: now_ms(),
        kind: EpisodicEventKind::UserMessage {
            text: "fallback_canary_token search verification".to_string(),
            attachments: vec![],
        },
        token_estimate: 8,
        git_ref: None,
        artifact_path: None,
    })?;
    {
        let wtxn = small_store.database().begin_write()?;
        let _ = wtxn.delete_multimap_table(IDX_EVENT_SEARCH);
        let _ = wtxn.open_multimap_table(IDX_EVENT_SEARCH)?;
        wtxn.commit()?;
    }
    let fallback = small_store.search_messages("fallback_canary_token", 10)?;
    assert!(fallback.used_linear_fallback);
    assert!(fallback.warning.is_some());
    assert_eq!(fallback.hits.len(), 1);
    Ok(())
}

#[test]
fn tst_003_05_session_json_export_import_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let src = AxionStore::open_and_migrate(dir.path().join("src.redb"))?;
    let session_id = next_ulid_bytes();
    src.upsert_session(&sample_session(session_id, "Portable Session"))?;

    for i in 1..=3 {
        src.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::AssistantMessage {
                text: format!("Exported reply #{i}"),
                reasoning_summary: Some(format!("Reason #{i}")),
                model_id: "gpt-4o".to_string(),
            },
            token_estimate: 20,
            git_ref: None,
            artifact_path: None,
        })?;
    }

    let exported = src.export_session_json(session_id)?;
    let dst = AxionStore::open_and_migrate(dir.path().join("dst.redb"))?;
    let imported_id = dst.import_session_json(&exported)?;
    assert_eq!(imported_id, session_id);
    assert_eq!(
        dst.get_session(session_id)?
            .ok_or("imported session missing")?
            .title,
        "Portable Session"
    );
    assert_eq!(dst.list_events(session_id, 0, 10)?.len(), 3);

    // Future schema version export must be refused rather than imported lossily (REQ-003-05 blocked path).
    let future_json = exported.replace("\"schema_version\": 1", "\"schema_version\": 99");
    let err = dst
        .import_session_json(&future_json)
        .err()
        .ok_or("expected future schema rejection")?;
    assert_eq!(err.code(), "AXION_ERR_STORAGE_MIGRATION");
    Ok(())
}

fn run_crash_worker() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = PathBuf::from(
        std::env::var("AXION_S07_DB_PATH")
            .map_err(|_| "AXION_S07_DB_PATH must be set for crash worker")?,
    );
    let target_commits: u64 = std::env::var("AXION_S07_TARGET_COMMITS")
        .map_err(|_| "AXION_S07_TARGET_COMMITS must be set")?
        .parse()?;
    let session_hex =
        std::env::var("AXION_S07_SESSION_HEX").map_err(|_| "AXION_S07_SESSION_HEX must be set")?;
    let mut session_id = [0u8; 16];
    for i in 0..16 {
        session_id[i] = u8::from_str_radix(&session_hex[i * 2..i * 2 + 2], 16)?;
    }

    let store = AxionStore::open_and_migrate(&db_path)?;
    store.upsert_session(&sample_session(session_id, "Crash Matrix Session"))?;
    for seq in 1..=target_commits {
        store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: format!("committed-turn-{seq}"),
                attachments: vec![],
            },
            token_estimate: 16,
            git_ref: None,
            artifact_path: None,
        })?;
    }

    // Signal parent that `target_commits` turns are durably committed.
    println!("AXION_COMMITTED:{target_commits}");
    use std::io::Write;
    let _ = std::io::stdout().flush();

    // Begin an uncommitted write transaction + active writes so the parent kills us mid-write.
    let wtxn = store.database().begin_write()?;
    {
        let mut tbl = wtxn.open_table(TABLE_EVENTS)?;
        let uncommitted = encode_envelope(&EpisodicEventRecord {
            session_id,
            seq: target_commits + 1,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: "uncommitted-inflight-turn".to_string(),
                attachments: vec![],
            },
            token_estimate: 16,
            git_ref: None,
            artifact_path: None,
        })?;
        tbl.insert((session_id, target_commits + 1), uncommitted.as_slice())?;
    }
    // Hold transaction open without committing until SIGKILL / TerminateProcess arrives.
    std::thread::sleep(std::time::Duration::from_secs(30));
    drop(wtxn);
    Ok(())
}

#[test]
fn tst_003_06_forced_kill_sigkill_crash_recovery_matrix() -> Result<(), Box<dyn std::error::Error>>
{
    if std::env::var("AXION_S07_CRASH_WORKER").ok().as_deref() == Some("1") {
        return run_crash_worker();
    }

    let exe = std::env::current_exe()?;
    let commit_points = [1u64, 5, 17, 42, 100];
    let mut matrix_results = Vec::new();

    for target_commits in commit_points {
        let dir = tempdir()?;
        let db_path = dir.path().join(format!("crash_{target_commits}.redb"));
        let session_id = next_ulid_bytes();
        let session_hex: String = session_id.iter().map(|b| format!("{b:02x}")).collect();

        let mut child = Command::new(&exe)
            .args([
                "--exact",
                "tst_003_06_forced_kill_sigkill_crash_recovery_matrix",
                "--nocapture",
            ])
            .env("AXION_S07_CRASH_WORKER", "1")
            .env("AXION_S07_DB_PATH", &db_path)
            .env("AXION_S07_TARGET_COMMITS", target_commits.to_string())
            .env("AXION_S07_SESSION_HEX", &session_hex)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;

        let stdout = child
            .stdout
            .take()
            .ok_or("failed to capture crash worker stdout")?;
        let mut reader = BufReader::new(stdout);
        let mut ready = false;
        let mut line = String::new();
        while reader.read_line(&mut line)? > 0 {
            if line.trim() == format!("AXION_COMMITTED:{target_commits}") {
                ready = true;
                break;
            }
            line.clear();
        }
        assert!(
            ready,
            "crash worker did not signal commit readiness at {target_commits}"
        );

        // Give the child a moment to enter its uncommitted write transaction, then force-kill!
        std::thread::sleep(std::time::Duration::from_millis(25));
        child.kill()?;
        let _ = child.wait()?;

        // Reopen database cleanly, rebuild views, verify ALL committed turns survived & uncommitted rolled back.
        let recovered = AxionStore::open_and_migrate(&db_path)?;
        let report = recovered.rebuild_session_views_with_quarantine(session_id)?;
        assert!(
            report.quarantined_segments.is_empty(),
            "unexpected corrupt segments after forced kill at {target_commits}: {:?}",
            report.quarantined_segments
        );
        let events = recovered.list_events(session_id, 0, usize::MAX)?;
        let views = recovered.list_message_views(session_id)?;
        assert_eq!(
            u64::try_from(events.len()).unwrap_or(0),
            target_commits,
            "committed turn count mismatch after forced kill at {target_commits}"
        );
        assert_eq!(
            u64::try_from(views.len()).unwrap_or(0),
            target_commits,
            "rebuilt view count mismatch after forced kill at {target_commits}"
        );
        for (idx, view) in views.iter().enumerate() {
            assert_eq!(view.text, format!("committed-turn-{}", idx + 1));
        }
        matrix_results.push((target_commits, events.len(), views.len(), 0usize));
    }

    println!(
        "TST-003-06 S-07 forced-kill crash matrix (commits, recovered_events, rebuilt_views, lost_turns): {matrix_results:?}"
    );
    Ok(())
}
