//! Thread-safe `AxionStore` façade over single-file `redb` ACID persistence.
//!
//! Enforces single-writer serialization (`PIT-005`), lock-free MVCC readers,
//! zero-plaintext-secret guards (`INV-012`), and monotonic append-only logs (`INV-009`).

use crate::StorageError;
use crate::codec::{decode_envelope, encode_envelope};
use crate::migrations::{
    META_KEY_ONBOARDING_STATE, MigrationReport, bootstrap_and_migrate_with_backup,
    create_migration_backup, read_schema_version,
};
use crate::schema::{
    ApprovalRecord, ArtifactIndexRecord, AuditLogRecord, AutomationRecord, AutomationRunRecord,
    BlackboardArtifactRecord, CURRENT_SCHEMA_VERSION, DagNodeRecord, DagRunRecord,
    EpisodicEventKind, EpisodicEventRecord, ExtensionKind, ExtensionRecord, Hash32,
    IDX_EVENT_SEARCH, IDX_MEMORY_BY_TAG, IDX_MEMORY_BY_WORKSPACE, IDX_SESSIONS_BY_WORKSPACE,
    IdBytes, MailboxMessageRecord, MaterializedMessageView, MigrationStep, ModelRecord,
    OnboardingStateRecord, PermissionTier, ProviderRecord, RoleRouteRecord, RuntimeDeviceRecord,
    SemanticMemoryRecord, SessionRecord, SessionUiStateRecord, StateCheckpointRecord,
    TABLE_AGENT_MAILBOX, TABLE_APPROVAL_QUEUE, TABLE_ARTIFACT_INDEX, TABLE_AUDIT_LOG,
    TABLE_AUTOMATION_RUNS, TABLE_AUTOMATIONS, TABLE_BLACKBOARD, TABLE_DAG_EDGES, TABLE_DAG_NODES,
    TABLE_DAG_RUNS, TABLE_EVENTS, TABLE_MESSAGE_VIEWS, TABLE_META, TABLE_MODELS, TABLE_PROVIDERS,
    TABLE_ROLE_ROUTING, TABLE_RUNTIME_DEVICES, TABLE_SEMANTIC_MEMORY, TABLE_SESSIONS,
    TABLE_SKILLS_AND_PROCEDURES, TABLE_STATE_CHECKPOINTS, TABLE_TEAM_RUNS, TABLE_WORKSPACES,
    TeamRunRecord, TimestampMs, WorkspaceRecord,
};
use redb::{
    Database, ReadableMultimapTable, ReadableTable, ReadableTableMetadata, WriteTransaction,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// One corrupted event segment isolated during view rebuild / recovery (REQ-003-02, S-07).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinedSegment {
    pub session_id: IdBytes,
    pub seq: u64,
    pub error_code: String,
    pub reason: String,
    pub raw_len: usize,
}

/// Recovery report produced by [`AxionStore::rebuild_session_views_with_quarantine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub session_id: IdBytes,
    pub intact_events: usize,
    pub rebuilt_views: usize,
    pub quarantined_segments: Vec<QuarantinedSegment>,
}

/// Cross-session search result with fallback telemetry (REQ-003-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOutcome {
    pub hits: Vec<MaterializedMessageView>,
    pub used_linear_fallback: bool,
    pub warning: Option<String>,
}

/// Versioned portable JSON session export envelope (REQ-003-05 / AC-003-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionExportDocument {
    pub format: String,
    pub schema_version: u32,
    pub encrypted: bool,
    pub exported_at_ms: TimestampMs,
    pub session: SessionRecord,
    pub events: Vec<EpisodicEventRecord>,
}

fn extract_view_fields(event: &EpisodicEventRecord) -> Option<(&'static str, String)> {
    match &event.kind {
        EpisodicEventKind::UserMessage { text, .. } => Some(("user", text.clone())),
        EpisodicEventKind::AssistantMessage { text, .. } => Some(("assistant", text.clone())),
        EpisodicEventKind::ToolInvocation {
            tool_name,
            args_json,
            ..
        } => Some(("tool_call", format!("{tool_name} {args_json}"))),
        EpisodicEventKind::ToolResult {
            tool_name,
            output_json,
            ..
        } => Some(("tool_result", format!("{tool_name} {output_json}"))),
        _ => None,
    }
}

fn tokenize_search_text(text: &str) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            for lc in ch.to_lowercase() {
                current.push(lc);
            }
        } else if !current.is_empty() {
            if current.len() >= 2 && current.len() <= 64 {
                tokens.insert(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        }
    }
    if current.len() >= 2 && current.len() <= 64 {
        tokens.insert(current);
    }
    tokens
}

/// Returns current UTC Unix timestamp in milliseconds.
#[must_use]
pub fn now_ms() -> TimestampMs {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Primary handle to AXION's embedded `redb` database.
#[derive(Clone)]
pub struct AxionStore {
    db: Arc<Database>,
    writer_lock: Arc<Mutex<()>>,
}

impl std::fmt::Debug for AxionStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AxionStore").finish_non_exhaustive()
    }
}

impl AxionStore {
    /// Opens or creates the `redb` file at `path` and atomically bootstraps/migrates all tables.
    pub fn open_and_migrate(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        Self::open_with_migrations(path, &[])
    }

    /// Opens or creates the `redb` file at `path`, applying any registered forward migrations.
    pub fn open_with_migrations(
        path: impl AsRef<Path>,
        steps: &[Box<dyn MigrationStep>],
    ) -> Result<Self, StorageError> {
        let (store, _) =
            Self::open_with_migrations_target(path, CURRENT_SCHEMA_VERSION, steps, None)?;
        Ok(store)
    }

    /// Opens or creates the `redb` file at `path`, migrating to `target_version` with a mandatory
    /// synced file backup prior to any schema upgrade (REQ-003-01 / AC-003-01).
    pub fn open_with_migrations_target(
        path: impl AsRef<Path>,
        target_version: u32,
        steps: &[Box<dyn MigrationStep>],
        backup_dir: Option<&Path>,
    ) -> Result<(Self, MigrationReport), StorageError> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|err| StorageError::Open(format!("{}: {err}", parent.display())))?;
        }

        let mut db = Database::create(path_ref)
            .map_err(|err| StorageError::Open(format!("{}: {err}", path_ref.display())))?;

        // Take the synced pre-migration file backup while the database handle is closed so
        // mandatory exclusive locks (Windows `LockFileEx`) never block `fs::copy` and the
        // copied snapshot is guaranteed quiescent on all platforms.
        let pre_created_backup = match read_schema_version(&db)? {
            Some(initial_ver) if initial_ver < target_version => {
                drop(db);
                let backup = create_migration_backup(path_ref, initial_ver, backup_dir)?;
                db = Database::create(path_ref)
                    .map_err(|err| StorageError::Open(format!("{}: {err}", path_ref.display())))?;
                Some(backup)
            }
            _ => None,
        };

        let report = bootstrap_and_migrate_with_backup(
            Some(path_ref),
            &db,
            target_version,
            steps,
            backup_dir,
            pre_created_backup,
        )?;

        Ok((
            Self {
                db: Arc::new(db),
                writer_lock: Arc::new(Mutex::new(())),
            },
            report,
        ))
    }

    /// Exposes the shared `redb::Database` handle for specialized engines (CodeGraph, DocGraph).
    #[must_use]
    pub fn database(&self) -> &Arc<Database> {
        &self.db
    }

    /// Acquires the single-writer serialization guard (`PIT-005`).
    pub fn lock_writer(&self) -> MutexGuard<'_, ()> {
        self.writer_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    // ------------------------------------------------------------------------
    // Meta & Onboarding
    // ------------------------------------------------------------------------

    /// Reads an arbitrary typed record from `TABLE_META`.
    pub fn get_meta<T: Serialize + DeserializeOwned>(
        &self,
        key: &str,
    ) -> Result<Option<T>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_META)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let Some(guard) = table
            .get(key)
            .map_err(|err| StorageError::Redb(err.to_string()))?
        else {
            return Ok(None);
        };
        Ok(Some(decode_envelope::<T>(guard.value())?.payload))
    }

    /// Writes a typed record into `TABLE_META`.
    pub fn put_meta<T: Serialize>(&self, key: &str, value: &T) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(value)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_META)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(key, bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Reads persisted 5-step onboarding state.
    pub fn get_onboarding_state(&self) -> Result<Option<OnboardingStateRecord>, StorageError> {
        self.get_meta(META_KEY_ONBOARDING_STATE)
    }

    /// Persists 5-step onboarding state after each step transition.
    pub fn save_onboarding_state(&self, state: &OnboardingStateRecord) -> Result<(), StorageError> {
        self.put_meta(META_KEY_ONBOARDING_STATE, state)
    }

    // ------------------------------------------------------------------------
    // Workspaces & Sessions
    // ------------------------------------------------------------------------

    /// Inserts or updates a workspace record.
    pub fn upsert_workspace(&self, record: &WorkspaceRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_WORKSPACES)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.workspace_id, bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Lists all registered workspaces in chronological ULID order.
    pub fn list_workspaces(&self) -> Result<Vec<WorkspaceRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_WORKSPACES)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            out.push(decode_envelope::<WorkspaceRecord>(val.value())?.payload);
        }
        Ok(out)
    }

    /// Inserts or updates a continuous zero-reset session and maintains workspace index.
    pub fn upsert_session(&self, record: &SessionRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_SESSIONS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.session_id, bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            if let Some(ws_id) = record.workspace_id {
                let mut idx = write_txn
                    .open_multimap_table(IDX_SESSIONS_BY_WORKSPACE)
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
                idx.insert(ws_id, record.session_id)
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
            }
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Fetches a session by ID.
    pub fn get_session(&self, session_id: IdBytes) -> Result<Option<SessionRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_SESSIONS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let Some(guard) = table
            .get(session_id)
            .map_err(|err| StorageError::Redb(err.to_string()))?
        else {
            return Ok(None);
        };
        Ok(Some(
            decode_envelope::<SessionRecord>(guard.value())?.payload,
        ))
    }

    /// Lists all sessions belonging to a workspace.
    pub fn list_sessions_by_workspace(
        &self,
        workspace_id: IdBytes,
    ) -> Result<Vec<SessionRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let idx = read_txn
            .open_multimap_table(IDX_SESSIONS_BY_WORKSPACE)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_SESSIONS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in idx
            .get(workspace_id)
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let sid = entry
                .map_err(|err| StorageError::Redb(err.to_string()))?
                .value();
            if let Some(guard) = table
                .get(sid)
                .map_err(|err| StorageError::Redb(err.to_string()))?
            {
                out.push(decode_envelope::<SessionRecord>(guard.value())?.payload);
            }
        }
        Ok(out)
    }

    /// Lists all sessions across workspaces.
    pub fn list_all_sessions(&self) -> Result<Vec<SessionRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_SESSIONS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            out.push(decode_envelope::<SessionRecord>(val.value())?.payload);
        }
        Ok(out)
    }

    // ------------------------------------------------------------------------
    // L2 Episodic Event Log & State Checkpoints (INV-009)
    // ------------------------------------------------------------------------

    /// Appends an immutable L2 episodic event with strict monotonic sequence assignment,
    /// atomically updating materialized message views and the cross-session search index.
    pub fn append_event(&self, event: EpisodicEventRecord) -> Result<u64, StorageError> {
        let seqs = self.append_events_batch(&[event])?;
        seqs.first()
            .copied()
            .ok_or_else(|| StorageError::Redb("append_events_batch returned empty seq".to_string()))
    }

    /// Appends a batch of immutable L2 episodic events in a single ACID write transaction,
    /// maintaining materialized views and search index atomically.
    pub fn append_events_batch(
        &self,
        events: &[EpisodicEventRecord],
    ) -> Result<Vec<u64>, StorageError> {
        if events.is_empty() {
            return Ok(Vec::new());
        }
        let _guard = self.lock_writer();
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut assigned = Vec::with_capacity(events.len());
        {
            let mut table = write_txn
                .open_table(TABLE_EVENTS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let mut views = write_txn
                .open_table(TABLE_MESSAGE_VIEWS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let mut search_idx = write_txn
                .open_multimap_table(IDX_EVENT_SEARCH)
                .map_err(|err| StorageError::Redb(err.to_string()))?;

            let mut seq_cache: std::collections::BTreeMap<IdBytes, u64> =
                std::collections::BTreeMap::new();

            for original in events {
                let mut event = original.clone();
                let next_seq = if let Some(last) = seq_cache.get_mut(&event.session_id) {
                    *last = last.saturating_add(1);
                    *last
                } else {
                    let start = (event.session_id, 0u64);
                    let end = (event.session_id, u64::MAX);
                    let found = table
                        .range(start..=end)
                        .map_err(|err| StorageError::Redb(err.to_string()))?
                        .next_back()
                        .transpose()
                        .map_err(|err| StorageError::Redb(err.to_string()))?
                        .map_or(1, |(k, _)| k.value().1.saturating_add(1));
                    seq_cache.insert(event.session_id, found);
                    found
                };

                event.seq = next_seq;
                let bytes = encode_envelope(&event)?;
                table
                    .insert((event.session_id, next_seq), bytes.as_slice())
                    .map_err(|err| StorageError::Redb(err.to_string()))?;

                if let Some((role, text)) = extract_view_fields(&event) {
                    let view = MaterializedMessageView {
                        session_id: event.session_id,
                        seq: next_seq,
                        role: role.to_string(),
                        text: text.clone(),
                        timestamp_ms: event.timestamp_ms,
                    };
                    let view_bytes = encode_envelope(&view)?;
                    views
                        .insert((event.session_id, next_seq), view_bytes.as_slice())
                        .map_err(|err| StorageError::Redb(err.to_string()))?;

                    for tok in tokenize_search_text(&text) {
                        search_idx
                            .insert(tok.as_str(), (event.session_id, next_seq))
                            .map_err(|err| StorageError::Redb(err.to_string()))?;
                    }
                }

                assigned.push(next_seq);
            }
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(assigned)
    }

    /// Reads materialized message views for `session_id` in chronological sequence order.
    pub fn list_message_views(
        &self,
        session_id: IdBytes,
    ) -> Result<Vec<MaterializedMessageView>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_MESSAGE_VIEWS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .range((session_id, 0u64)..=(session_id, u64::MAX))
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            out.push(decode_envelope::<MaterializedMessageView>(val.value())?.payload);
        }
        Ok(out)
    }

    /// Rebuilds materialized views for `session_id` from `TABLE_EVENTS`, quarantining any corrupt
    /// log segment instead of crashing and surfacing a structured [`RecoveryReport`] (REQ-003-02).
    pub fn rebuild_session_views_with_quarantine(
        &self,
        session_id: IdBytes,
    ) -> Result<RecoveryReport, StorageError> {
        let _guard = self.lock_writer();
        let mut intact_events = Vec::new();
        let mut quarantined_segments = Vec::new();

        {
            let read_txn = self
                .db
                .begin_read()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let table = read_txn
                .open_table(TABLE_EVENTS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            for entry in table
                .range((session_id, 0u64)..=(session_id, u64::MAX))
                .map_err(|err| StorageError::Redb(err.to_string()))?
            {
                let (key, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
                let seq = key.value().1;
                let raw = val.value();
                match decode_envelope::<EpisodicEventRecord>(raw) {
                    Ok(env) => intact_events.push(env.payload),
                    Err(err) => quarantined_segments.push(QuarantinedSegment {
                        session_id,
                        seq,
                        error_code: err.code().to_string(),
                        reason: err.to_string(),
                        raw_len: raw.len(),
                    }),
                }
            }
        }

        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut rebuilt_views = 0usize;
        {
            let mut views = write_txn
                .open_table(TABLE_MESSAGE_VIEWS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            // Remove previous view entries for this session before rebuilding cleanly.
            let old_keys: Vec<(IdBytes, u64)> = views
                .range((session_id, 0u64)..=(session_id, u64::MAX))
                .map_err(|err| StorageError::Redb(err.to_string()))?
                .map(|r| {
                    r.map(|(k, _)| k.value())
                        .map_err(|err| StorageError::Redb(err.to_string()))
                })
                .collect::<Result<Vec<_>, _>>()?;
            for k in old_keys {
                let _ = views.remove(k);
            }

            let mut search_idx = write_txn
                .open_multimap_table(IDX_EVENT_SEARCH)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            for event in &intact_events {
                if let Some((role, text)) = extract_view_fields(event) {
                    let view = MaterializedMessageView {
                        session_id: event.session_id,
                        seq: event.seq,
                        role: role.to_string(),
                        text: text.clone(),
                        timestamp_ms: event.timestamp_ms,
                    };
                    let bytes = encode_envelope(&view)?;
                    views
                        .insert((event.session_id, event.seq), bytes.as_slice())
                        .map_err(|err| StorageError::Redb(err.to_string()))?;
                    for tok in tokenize_search_text(&text) {
                        search_idx
                            .insert(tok.as_str(), (event.session_id, event.seq))
                            .map_err(|err| StorageError::Redb(err.to_string()))?;
                    }
                    rebuilt_views += 1;
                }
            }
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;

        Ok(RecoveryReport {
            session_id,
            intact_events: intact_events.len(),
            rebuilt_views,
            quarantined_segments,
        })
    }

    /// Searches messages across all sessions via `IDX_EVENT_SEARCH` (target `< 200 ms` at 100k
    /// messages, REQ-003-04), automatically falling back to linear scan with a warning if the
    /// index is empty while events exist.
    pub fn search_messages(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<SearchOutcome, StorageError> {
        let tokens: Vec<String> = tokenize_search_text(query).into_iter().collect();
        if tokens.is_empty() || limit == 0 {
            return Ok(SearchOutcome {
                hits: Vec::new(),
                used_linear_fallback: false,
                warning: None,
            });
        }

        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let search_idx = read_txn
            .open_multimap_table(IDX_EVENT_SEARCH)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let views = read_txn
            .open_table(TABLE_MESSAGE_VIEWS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;

        let idx_empty = search_idx
            .is_empty()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let views_empty = views
            .is_empty()
            .map_err(|err| StorageError::Redb(err.to_string()))?;

        if idx_empty && !views_empty {
            // REQ-003-04 blocked path: stale/empty index falls back to linear scan with warning.
            let mut hits = Vec::new();
            for entry in views
                .iter()
                .map_err(|err| StorageError::Redb(err.to_string()))?
            {
                let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
                if let Ok(env) = decode_envelope::<MaterializedMessageView>(val.value()) {
                    let lower = env.payload.text.to_ascii_lowercase();
                    if tokens.iter().all(|t| lower.contains(t.as_str())) {
                        hits.push(env.payload);
                        if hits.len() >= limit {
                            break;
                        }
                    }
                }
            }
            return Ok(SearchOutcome {
                hits,
                used_linear_fallback: true,
                warning: Some(
                    "search index empty/stale; served via linear scan fallback (rebuild recommended)"
                        .to_string(),
                ),
            });
        }

        // Load posting sets for each query token and intersect from smallest to largest.
        let mut posting_sets: Vec<BTreeSet<(IdBytes, u64)>> = Vec::with_capacity(tokens.len());
        for tok in &tokens {
            let mut set = BTreeSet::new();
            for item in search_idx
                .get(tok.as_str())
                .map_err(|err| StorageError::Redb(err.to_string()))?
            {
                let key = item
                    .map_err(|err| StorageError::Redb(err.to_string()))?
                    .value();
                set.insert(key);
            }
            if set.is_empty() {
                return Ok(SearchOutcome {
                    hits: Vec::new(),
                    used_linear_fallback: false,
                    warning: None,
                });
            }
            posting_sets.push(set);
        }

        posting_sets.sort_by_key(BTreeSet::len);
        let mut iter = posting_sets.into_iter();
        let mut candidate_keys = iter.next().unwrap_or_default();
        for next_set in iter {
            candidate_keys.retain(|k| next_set.contains(k));
            if candidate_keys.is_empty() {
                break;
            }
        }

        let mut hits = Vec::with_capacity(candidate_keys.len().min(limit));
        for key in candidate_keys.into_iter().take(limit) {
            if let Some(guard) = views
                .get(key)
                .map_err(|err| StorageError::Redb(err.to_string()))?
            {
                hits.push(decode_envelope::<MaterializedMessageView>(guard.value())?.payload);
            }
        }

        Ok(SearchOutcome {
            hits,
            used_linear_fallback: false,
            warning: None,
        })
    }

    /// Stores a content-addressed artifact blob on disk under `artifacts_dir` indexed in `redb`.
    /// Identical byte payloads deduplicate cleanly onto the same `<blake3>.blob` file (REQ-003-03).
    pub fn put_artifact(
        &self,
        artifacts_dir: &Path,
        bytes: &[u8],
        mime_type: &str,
    ) -> Result<ArtifactIndexRecord, StorageError> {
        let digest = blake3::hash(bytes);
        let hash: Hash32 = *digest.as_bytes();
        let hash_hex = digest.to_hex().to_string();
        let relative_path = format!("{hash_hex}.blob");
        let full_path = artifacts_dir.join(&relative_path);

        std::fs::create_dir_all(artifacts_dir)
            .map_err(|err| StorageError::Open(format!("{}: {err}", artifacts_dir.display())))?;
        if !full_path.is_file() {
            std::fs::write(&full_path, bytes)
                .map_err(|err| StorageError::Open(format!("{}: {err}", full_path.display())))?;
        }

        let record = ArtifactIndexRecord {
            hash,
            hash_hex,
            relative_path,
            byte_len: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            mime_type: mime_type.to_string(),
            created_at_ms: now_ms(),
        };

        let _guard = self.lock_writer();
        let encoded = encode_envelope(&record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_ARTIFACT_INDEX)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            if table
                .get(hash)
                .map_err(|err| StorageError::Redb(err.to_string()))?
                .is_none()
            {
                table
                    .insert(hash, encoded.as_slice())
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
            }
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(record)
    }

    /// Reads an indexed artifact record and verifies its content-addressed blob bytes on disk.
    pub fn get_artifact_bytes(
        &self,
        artifacts_dir: &Path,
        hash: Hash32,
    ) -> Result<Option<(ArtifactIndexRecord, Vec<u8>)>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_ARTIFACT_INDEX)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let Some(guard) = table
            .get(hash)
            .map_err(|err| StorageError::Redb(err.to_string()))?
        else {
            return Ok(None);
        };
        let record = decode_envelope::<ArtifactIndexRecord>(guard.value())?.payload;
        let full_path = artifacts_dir.join(&record.relative_path);
        let bytes = std::fs::read(&full_path)
            .map_err(|err| StorageError::Corrupt(format!("artifact blob missing: {err}")))?;
        if *blake3::hash(&bytes).as_bytes() != hash {
            return Err(StorageError::Corrupt(
                "content-addressed artifact blake3 digest mismatch".to_string(),
            ));
        }
        Ok(Some((record, bytes)))
    }

    /// Exports a session and its complete append-only event log as documented versioned JSON (REQ-003-05).
    pub fn export_session_json(&self, session_id: IdBytes) -> Result<String, StorageError> {
        let Some(session) = self.get_session(session_id)? else {
            return Err(StorageError::Corrupt(format!(
                "cannot export missing session {session_id:x?}"
            )));
        };
        let events = self.list_events(session_id, 0, usize::MAX)?;
        let doc = SessionExportDocument {
            format: "axion-session-export/1".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            encrypted: false,
            exported_at_ms: now_ms(),
            session,
            events,
        };
        serde_json::to_string_pretty(&doc).map_err(|err| StorageError::Codec(err.to_string()))
    }

    /// Imports a documented versioned JSON session export into this store (REQ-003-05).
    /// Refuses lossy imports from unsupported newer schema versions unless migrated.
    pub fn import_session_json(&self, json: &str) -> Result<IdBytes, StorageError> {
        let doc: SessionExportDocument =
            serde_json::from_str(json).map_err(|err| StorageError::Codec(err.to_string()))?;
        if doc.format != "axion-session-export/1" {
            return Err(StorageError::Migration(format!(
                "unsupported session export format: {}",
                doc.format
            )));
        }
        if doc.schema_version > CURRENT_SCHEMA_VERSION {
            return Err(StorageError::Migration(format!(
                "refusing lossy import: export schema v{} exceeds supported v{}",
                doc.schema_version, CURRENT_SCHEMA_VERSION
            )));
        }
        self.upsert_session(&doc.session)?;
        if !doc.events.is_empty() {
            self.append_events_batch(&doc.events)?;
        }
        Ok(doc.session.session_id)
    }

    /// Reads L2 episodic events for a session starting at `from_seq` (inclusive).
    pub fn list_events(
        &self,
        session_id: IdBytes,
        from_seq: u64,
        limit: usize,
    ) -> Result<Vec<EpisodicEventRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_EVENTS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .range((session_id, from_seq)..=(session_id, u64::MAX))
            .map_err(|err| StorageError::Redb(err.to_string()))?
            .take(limit)
        {
            let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            out.push(decode_envelope::<EpisodicEventRecord>(val.value())?.payload);
        }
        Ok(out)
    }

    /// Stores a lossless compaction `StateCheckpointRecord` for `(session_id, generation)`.
    pub fn put_state_checkpoint(
        &self,
        checkpoint: &StateCheckpointRecord,
    ) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(checkpoint)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_STATE_CHECKPOINTS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(
                    (checkpoint.session_id, checkpoint.generation),
                    bytes.as_slice(),
                )
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Returns the newest `StateCheckpointRecord` for a session, if any.
    pub fn latest_state_checkpoint(
        &self,
        session_id: IdBytes,
    ) -> Result<Option<StateCheckpointRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_STATE_CHECKPOINTS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let Some(entry) = table
            .range((session_id, 0u32)..=(session_id, u32::MAX))
            .map_err(|err| StorageError::Redb(err.to_string()))?
            .next_back()
            .transpose()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        else {
            return Ok(None);
        };
        Ok(Some(
            decode_envelope::<StateCheckpointRecord>(entry.1.value())?.payload,
        ))
    }

    // ------------------------------------------------------------------------
    // L3 Semantic Memory & L4 Extensions
    // ------------------------------------------------------------------------

    /// Stores an L3 semantic memory entry and updates workspace & normalized tag indices.
    pub fn put_semantic_memory(&self, record: &SemanticMemoryRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_SEMANTIC_MEMORY)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.memory_id, bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            if let Some(ws_id) = record.workspace_id {
                let mut ws_idx = write_txn
                    .open_multimap_table(IDX_MEMORY_BY_WORKSPACE)
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
                ws_idx
                    .insert(ws_id, record.memory_id)
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
            }
            let mut tag_idx = write_txn
                .open_multimap_table(IDX_MEMORY_BY_TAG)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            for tag in &record.tags {
                let norm = tag.trim().to_ascii_lowercase();
                if !norm.is_empty() {
                    tag_idx
                        .insert(norm.as_str(), record.memory_id)
                        .map_err(|err| StorageError::Redb(err.to_string()))?;
                }
            }
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Queries L3 semantic memories by normalized lowercase tag.
    pub fn query_semantic_memory_by_tag(
        &self,
        tag: &str,
    ) -> Result<Vec<SemanticMemoryRecord>, StorageError> {
        let norm = tag.trim().to_ascii_lowercase();
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let tag_idx = read_txn
            .open_multimap_table(IDX_MEMORY_BY_TAG)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_SEMANTIC_MEMORY)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in tag_idx
            .get(norm.as_str())
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let mem_id = entry
                .map_err(|err| StorageError::Redb(err.to_string()))?
                .value();
            if let Some(guard) = table
                .get(mem_id)
                .map_err(|err| StorageError::Redb(err.to_string()))?
            {
                out.push(decode_envelope::<SemanticMemoryRecord>(guard.value())?.payload);
            }
        }
        Ok(out)
    }

    /// Upserts an L4 Skill, Plugin, MCP Server, Slash Command, or Lifecycle Hook.
    pub fn upsert_extension(&self, record: &ExtensionRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_SKILLS_AND_PROCEDURES)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(
                    (record.kind as u8, record.canonical_id.as_str()),
                    bytes.as_slice(),
                )
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Lists all L4 extensions matching a given [`ExtensionKind`].
    pub fn list_extensions_by_kind(
        &self,
        kind: ExtensionKind,
    ) -> Result<Vec<ExtensionRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_SKILLS_AND_PROCEDURES)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let target = kind as u8;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (k, v) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            if k.value().0 == target {
                out.push(decode_envelope::<ExtensionRecord>(v.value())?.payload);
            }
        }
        Ok(out)
    }

    // ------------------------------------------------------------------------
    // Durable Execution DAG & P2P Agent Teams
    // ------------------------------------------------------------------------

    /// Upserts a durable DAG run.
    pub fn upsert_dag_run(&self, record: &DagRunRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_DAG_RUNS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.run_id, bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Upserts a durable DAG node.
    pub fn upsert_dag_node(&self, record: &DagNodeRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_DAG_NODES)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert((record.run_id, record.node_id.as_str()), bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Adds a directed parent -> child dependency edge for a DAG run.
    pub fn add_dag_edge(
        &self,
        run_id: IdBytes,
        parent_node_id: &str,
        child_node_id: &str,
    ) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_multimap_table(TABLE_DAG_EDGES)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert((run_id, parent_node_id), child_node_id)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Lists all DAG nodes belonging to a `run_id`.
    pub fn list_dag_nodes(&self, run_id: IdBytes) -> Result<Vec<DagNodeRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_DAG_NODES)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (k, v) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            if k.value().0 == run_id {
                out.push(decode_envelope::<DagNodeRecord>(v.value())?.payload);
            }
        }
        Ok(out)
    }

    /// Lists all directed `(parent_node_id, child_node_id)` edges for a DAG run.
    pub fn list_dag_edges(&self, run_id: IdBytes) -> Result<Vec<(String, String)>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_multimap_table(TABLE_DAG_EDGES)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (k, vals) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            if k.value().0 == run_id {
                let parent = k.value().1.to_string();
                for v in vals {
                    let child = v
                        .map_err(|err| StorageError::Redb(err.to_string()))?
                        .value()
                        .to_string();
                    out.push((parent.clone(), child));
                }
            }
        }
        Ok(out)
    }

    /// Lists all versioned artifacts on the Shared Blackboard for `team_run_id`.
    pub fn list_blackboard_artifacts(
        &self,
        team_run_id: IdBytes,
    ) -> Result<Vec<BlackboardArtifactRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_BLACKBOARD)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (k, v) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            if k.value().0 == team_run_id {
                out.push(decode_envelope::<BlackboardArtifactRecord>(v.value())?.payload);
            }
        }
        Ok(out)
    }

    /// Lists all peer-to-peer Mailbox messages addressed to `recipient_key` in `team_run_id`.
    pub fn list_mailbox_messages(
        &self,
        team_run_id: IdBytes,
        recipient_key: &str,
    ) -> Result<Vec<MailboxMessageRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_AGENT_MAILBOX)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (k, v) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            if k.value().0 == team_run_id && k.value().1 == recipient_key {
                out.push(decode_envelope::<MailboxMessageRecord>(v.value())?.payload);
            }
        }
        Ok(out)
    }

    /// Upserts a Peer-to-Peer Agent Team run.
    pub fn upsert_team_run(&self, record: &TeamRunRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_TEAM_RUNS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.team_run_id, bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Writes a versioned artifact to the Shared Blackboard.
    pub fn put_blackboard_artifact(
        &self,
        artifact: &BlackboardArtifactRecord,
    ) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(artifact)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_BLACKBOARD)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(
                    (
                        artifact.team_run_id,
                        artifact.artifact_key.as_str(),
                        artifact.version,
                    ),
                    bytes.as_slice(),
                )
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Appends a typed peer-to-peer message to `TABLE_AGENT_MAILBOX`.
    pub fn append_mailbox_message(
        &self,
        recipient_key: &str,
        message: &MailboxMessageRecord,
    ) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(message)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_AGENT_MAILBOX)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(
                    (message.team_run_id, recipient_key, message.msg_seq),
                    bytes.as_slice(),
                )
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    // ------------------------------------------------------------------------
    // AI Gateway Providers, Models & Role Routing (Zero Plaintext Secret Guard)
    // ------------------------------------------------------------------------

    /// Upserts an AI provider config. Strictly rejects accidental plaintext keys (`INV-012`).
    pub fn upsert_provider(&self, record: &ProviderRecord) -> Result<(), StorageError> {
        if let Some(ref secret_ref) = record.secret_ref
            && (secret_ref.starts_with("sk-")
                || secret_ref.starts_with("AIza")
                || secret_ref.starts_with("gsk_")
                || secret_ref.contains('\n'))
        {
            return Err(StorageError::Corrupt(
                "INV-012 violation: raw API secret rejected; store opaque OS Keychain secret_ref only"
                    .to_string(),
            ));
        }
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_PROVIDERS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.provider_id.as_str(), bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Lists all configured AI providers.
    pub fn list_providers(&self) -> Result<Vec<ProviderRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_PROVIDERS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            out.push(decode_envelope::<ProviderRecord>(val.value())?.payload);
        }
        Ok(out)
    }

    /// Upserts a model descriptor under a provider.
    pub fn upsert_model(&self, record: &ModelRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_MODELS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(
                    (record.provider_id.as_str(), record.model_id.as_str()),
                    bytes.as_slice(),
                )
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Lists all models registered for a provider.
    pub fn list_models_by_provider(
        &self,
        provider_id: &str,
    ) -> Result<Vec<ModelRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_MODELS)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (k, v) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            if k.value().0 == provider_id {
                out.push(decode_envelope::<ModelRecord>(v.value())?.payload);
            }
        }
        Ok(out)
    }

    /// Upserts a per-role model route override.
    pub fn upsert_role_route(&self, record: &RoleRouteRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_ROLE_ROUTING)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.role_key.as_str(), bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    // ------------------------------------------------------------------------
    // Automations, HITL Approvals, Runtime Devices & Audit Log
    // ------------------------------------------------------------------------

    /// Upserts an automation definition.
    pub fn upsert_automation(&self, record: &AutomationRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_AUTOMATIONS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.automation_id, bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Upserts an automation execution record for Mission Control.
    pub fn upsert_automation_run(&self, record: &AutomationRunRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_AUTOMATION_RUNS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert((record.automation_id, record.run_id), bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Upserts an HITL approval entry (`Needs Your Action`).
    pub fn upsert_approval(&self, record: &ApprovalRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_APPROVAL_QUEUE)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.approval_id, bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Lists all HITL approvals.
    pub fn list_approvals(&self) -> Result<Vec<ApprovalRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_APPROVAL_QUEUE)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            out.push(decode_envelope::<ApprovalRecord>(val.value())?.payload);
        }
        Ok(out)
    }

    /// Upserts a provisioned mobile/desktop runtime device record.
    pub fn upsert_runtime_device(&self, record: &RuntimeDeviceRecord) -> Result<(), StorageError> {
        let _guard = self.lock_writer();
        let bytes = encode_envelope(record)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut table = write_txn
                .open_table(TABLE_RUNTIME_DEVICES)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            table
                .insert(record.device_id.as_str(), bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(())
    }

    /// Appends an immutable entry to `TABLE_AUDIT_LOG` with strictly monotonic sequence.
    pub fn append_audit_log(
        &self,
        session_id: Option<IdBytes>,
        actor: &str,
        event_type: &str,
        permission_tier: PermissionTier,
        outcome: &str,
        detail_json: &str,
    ) -> Result<u64, StorageError> {
        let _guard = self.lock_writer();
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let seq = Self::append_audit_in_txn(
            &write_txn,
            session_id,
            actor,
            event_type,
            permission_tier,
            outcome,
            detail_json,
        )?;
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(seq)
    }

    pub(crate) fn append_audit_in_txn(
        write_txn: &WriteTransaction,
        session_id: Option<IdBytes>,
        actor: &str,
        event_type: &str,
        permission_tier: PermissionTier,
        outcome: &str,
        detail_json: &str,
    ) -> Result<u64, StorageError> {
        let mut table = write_txn
            .open_table(TABLE_AUDIT_LOG)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let next_seq = table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
            .next_back()
            .transpose()
            .map_err(|err| StorageError::Redb(err.to_string()))?
            .map_or(1, |(k, _)| k.value().saturating_add(1));

        let record = AuditLogRecord {
            seq: next_seq,
            timestamp_ms: now_ms(),
            session_id,
            actor: actor.to_string(),
            event_type: event_type.to_string(),
            permission_tier,
            outcome: outcome.to_string(),
            detail_json: detail_json.to_string(),
        };
        let bytes = encode_envelope(&record)?;
        table
            .insert(next_seq, bytes.as_slice())
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(next_seq)
    }

    /// Reads all audit log entries in ascending sequence order.
    pub fn list_audit_logs(&self) -> Result<Vec<AuditLogRecord>, StorageError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let table = read_txn
            .open_table(TABLE_AUDIT_LOG)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut out = Vec::new();
        for entry in table
            .iter()
            .map_err(|err| StorageError::Redb(err.to_string()))?
        {
            let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
            out.push(decode_envelope::<AuditLogRecord>(val.value())?.payload);
        }
        Ok(out)
    }

    // ------------------------------------------------------------------------
    // Per-Session UI State (Right Dock Tab, Dock Width, Scroll Anchor — AC-009-03/05)
    // ------------------------------------------------------------------------

    fn session_ui_state_key(session_id: IdBytes) -> String {
        let mut hex = String::with_capacity(32);
        for b in session_id {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
        format!("session_ui_state:{hex}")
    }

    /// Persists normalized right-dock & scroll state for `state.session_id` in `TABLE_META`.
    pub fn save_session_ui_state(&self, state: &SessionUiStateRecord) -> Result<(), StorageError> {
        let normalized = state.clone().normalized();
        let key = Self::session_ui_state_key(normalized.session_id);
        self.put_meta(&key, &normalized)
    }

    /// Loads persisted right-dock & scroll state for `session_id`, or `None` if never saved.
    pub fn get_session_ui_state(
        &self,
        session_id: IdBytes,
    ) -> Result<Option<SessionUiStateRecord>, StorageError> {
        let key = Self::session_ui_state_key(session_id);
        Ok(self
            .get_meta::<SessionUiStateRecord>(&key)?
            .map(SessionUiStateRecord::normalized))
    }
}
