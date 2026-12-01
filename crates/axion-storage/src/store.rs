//! Thread-safe `AxionStore` façade over single-file `redb` ACID persistence.
//!
//! Enforces single-writer serialization (`PIT-005`), lock-free MVCC readers,
//! zero-plaintext-secret guards (`INV-012`), and monotonic append-only logs (`INV-009`).

use crate::StorageError;
use crate::codec::{decode_envelope, encode_envelope};
use crate::migrations::{META_KEY_ONBOARDING_STATE, bootstrap_and_migrate};
use crate::schema::{
    ApprovalRecord, AuditLogRecord, AutomationRecord, AutomationRunRecord,
    BlackboardArtifactRecord, DagNodeRecord, DagRunRecord, EpisodicEventRecord, ExtensionKind,
    ExtensionRecord, IDX_MEMORY_BY_TAG, IDX_MEMORY_BY_WORKSPACE, IDX_SESSIONS_BY_WORKSPACE,
    IdBytes, MailboxMessageRecord, MigrationStep, ModelRecord, OnboardingStateRecord,
    PermissionTier, ProviderRecord, RoleRouteRecord, RuntimeDeviceRecord, SemanticMemoryRecord,
    SessionRecord, StateCheckpointRecord, TABLE_AGENT_MAILBOX, TABLE_APPROVAL_QUEUE,
    TABLE_AUDIT_LOG, TABLE_AUTOMATION_RUNS, TABLE_AUTOMATIONS, TABLE_BLACKBOARD, TABLE_DAG_EDGES,
    TABLE_DAG_NODES, TABLE_DAG_RUNS, TABLE_EVENTS, TABLE_META, TABLE_MODELS, TABLE_PROVIDERS,
    TABLE_ROLE_ROUTING, TABLE_RUNTIME_DEVICES, TABLE_SEMANTIC_MEMORY, TABLE_SESSIONS,
    TABLE_SKILLS_AND_PROCEDURES, TABLE_STATE_CHECKPOINTS, TABLE_TEAM_RUNS, TABLE_WORKSPACES,
    TeamRunRecord, TimestampMs, WorkspaceRecord,
};
use redb::{Database, ReadableMultimapTable, ReadableTable, WriteTransaction};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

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
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|err| StorageError::Open(format!("{}: {err}", parent.display())))?;
        }

        let db = Database::create(path_ref)
            .map_err(|err| StorageError::Open(format!("{}: {err}", path_ref.display())))?;
        bootstrap_and_migrate(&db, steps)?;

        Ok(Self {
            db: Arc::new(db),
            writer_lock: Arc::new(Mutex::new(())),
        })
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

    /// Appends an immutable L2 episodic event with strict monotonic sequence assignment.
    pub fn append_event(&self, mut event: EpisodicEventRecord) -> Result<u64, StorageError> {
        let _guard = self.lock_writer();
        let write_txn = self
            .db
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let assigned_seq = {
            let mut table = write_txn
                .open_table(TABLE_EVENTS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let start = (event.session_id, 0u64);
            let end = (event.session_id, u64::MAX);
            let next_seq = table
                .range(start..=end)
                .map_err(|err| StorageError::Redb(err.to_string()))?
                .next_back()
                .transpose()
                .map_err(|err| StorageError::Redb(err.to_string()))?
                .map_or(1, |(k, _)| k.value().1.saturating_add(1));

            event.seq = next_seq;
            let bytes = encode_envelope(&event)?;
            table
                .insert((event.session_id, next_seq), bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            next_seq
        };
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        Ok(assigned_seq)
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
}
