//! ACID `redb` table bootstrap & forward-only schema migration runner.

use crate::StorageError;
use crate::codec::{decode_envelope, encode_envelope};
use crate::schema::{
    CURRENT_SCHEMA_VERSION, IDX_CODEGRAPH_BY_FILE, IDX_CODEGRAPH_BY_SYMBOL, IDX_DOCGRAPH_BY_PATH,
    IDX_MEMORY_BY_TAG, IDX_MEMORY_BY_WORKSPACE, IDX_SAVEPOINTS_BY_RUN, IDX_SESSIONS_BY_WORKSPACE,
    MigrationStep, TABLE_AGENT_MAILBOX, TABLE_APPROVAL_QUEUE, TABLE_AUDIT_LOG,
    TABLE_AUTOMATION_RUNS, TABLE_AUTOMATIONS, TABLE_BLACKBOARD, TABLE_CODEGRAPH_EDGES,
    TABLE_CODEGRAPH_FILE_HASHES, TABLE_CODEGRAPH_NODES, TABLE_DAG_EDGES, TABLE_DAG_NODES,
    TABLE_DAG_RUNS, TABLE_DOCGRAPH_NODES, TABLE_EVENTS, TABLE_META, TABLE_MODELS, TABLE_PROVIDERS,
    TABLE_ROLE_ROUTING, TABLE_RUNTIME_DEVICES, TABLE_SAVEPOINTS, TABLE_SEMANTIC_MEMORY,
    TABLE_SESSIONS, TABLE_SKILLS_AND_PROCEDURES, TABLE_STATE_CHECKPOINTS, TABLE_TEAM_RUNS,
    TABLE_WORKSPACES,
};
use redb::{Database, WriteTransaction};

/// Key under [`TABLE_META`] holding the current schema version (`Envelope<u32>`).
pub const META_KEY_SCHEMA_VERSION: &str = "schema_version";

/// Key under [`TABLE_META`] holding the installation ULID (`Envelope<[u8; 16]>`).
pub const META_KEY_INSTALLATION_ID: &str = "installation_id";

/// Key under [`TABLE_META`] holding [`crate::schema::OnboardingStateRecord`].
pub const META_KEY_ONBOARDING_STATE: &str = "onboarding_state";

/// Opens and initializes every canonical `redb` table and multimap index inside one write txn.
pub fn initialize_all_tables(write_txn: &WriteTransaction) -> Result<(), StorageError> {
    let map_err = |err: redb::TableError| StorageError::Redb(err.to_string());

    let _ = write_txn.open_table(TABLE_META).map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_WORKSPACES).map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_SESSIONS).map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(IDX_SESSIONS_BY_WORKSPACE)
        .map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_EVENTS).map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_STATE_CHECKPOINTS)
        .map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_SEMANTIC_MEMORY)
        .map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(IDX_MEMORY_BY_WORKSPACE)
        .map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(IDX_MEMORY_BY_TAG)
        .map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_SKILLS_AND_PROCEDURES)
        .map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_DAG_RUNS).map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_DAG_NODES).map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(TABLE_DAG_EDGES)
        .map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_SAVEPOINTS).map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(IDX_SAVEPOINTS_BY_RUN)
        .map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_TEAM_RUNS).map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_BLACKBOARD).map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_AGENT_MAILBOX).map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_PROVIDERS).map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_MODELS).map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_ROLE_ROUTING).map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_CODEGRAPH_NODES)
        .map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(TABLE_CODEGRAPH_EDGES)
        .map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(IDX_CODEGRAPH_BY_FILE)
        .map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(IDX_CODEGRAPH_BY_SYMBOL)
        .map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_CODEGRAPH_FILE_HASHES)
        .map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_DOCGRAPH_NODES)
        .map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(IDX_DOCGRAPH_BY_PATH)
        .map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_AUTOMATIONS).map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_AUTOMATION_RUNS)
        .map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_APPROVAL_QUEUE)
        .map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_RUNTIME_DEVICES)
        .map_err(map_err)?;
    let _ = write_txn.open_table(TABLE_AUDIT_LOG).map_err(map_err)?;

    Ok(())
}

/// Bootstraps a new database or runs forward-only migrations guarded by a `redb::Savepoint`.
pub fn bootstrap_and_migrate(
    db: &Database,
    steps: &[Box<dyn MigrationStep>],
) -> Result<u32, StorageError> {
    let existing_version = read_schema_version(db)?;

    match existing_version {
        None => {
            let write_txn = db
                .begin_write()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            initialize_all_tables(&write_txn)?;
            {
                let mut meta = write_txn
                    .open_table(TABLE_META)
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
                let ver_bytes = encode_envelope(&CURRENT_SCHEMA_VERSION)?;
                meta.insert(META_KEY_SCHEMA_VERSION, ver_bytes.as_slice())
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
                let install_id = crate::next_ulid_bytes();
                let id_bytes = encode_envelope(&install_id)?;
                meta.insert(META_KEY_INSTALLATION_ID, id_bytes.as_slice())
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
            }
            write_txn
                .commit()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            tracing::info!(
                schema_version = CURRENT_SCHEMA_VERSION,
                "Initialized fresh AXION redb schema"
            );
            Ok(CURRENT_SCHEMA_VERSION)
        }
        Some(ver) if ver == CURRENT_SCHEMA_VERSION => {
            // Ensure any newly added tables on same schema version exist.
            let write_txn = db
                .begin_write()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            initialize_all_tables(&write_txn)?;
            write_txn
                .commit()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            Ok(ver)
        }
        Some(ver) if ver > CURRENT_SCHEMA_VERSION => Err(StorageError::Migration(format!(
            "database schema version {ver} is newer than supported version {CURRENT_SCHEMA_VERSION}"
        ))),
        Some(mut current_ver) => {
            let sp_txn = db
                .begin_write()
                .map_err(|err| StorageError::Migration(err.to_string()))?;
            let sp_id = sp_txn
                .persistent_savepoint()
                .map_err(|err| StorageError::Migration(err.to_string()))?;
            sp_txn
                .commit()
                .map_err(|err| StorageError::Migration(err.to_string()))?;

            while current_ver < CURRENT_SCHEMA_VERSION {
                let Some(step) = steps.iter().find(|s| s.source_version() == current_ver) else {
                    restore_migration_savepoint(db, sp_id);
                    return Err(StorageError::Migration(format!(
                        "missing migration step from version {current_ver} to {CURRENT_SCHEMA_VERSION}"
                    )));
                };

                let txn = db
                    .begin_write()
                    .map_err(|err| StorageError::Migration(err.to_string()))?;
                if let Err(err) = step.apply(&txn) {
                    drop(txn);
                    restore_migration_savepoint(db, sp_id);
                    return Err(StorageError::Migration(format!(
                        "migration {}->{} ({}) failed: {err}",
                        step.source_version(),
                        step.target_version(),
                        step.description()
                    )));
                }
                let next_ver = step.target_version();
                let ver_bytes = encode_envelope(&next_ver)?;
                {
                    let mut meta = txn
                        .open_table(TABLE_META)
                        .map_err(|err| StorageError::Migration(err.to_string()))?;
                    meta.insert(META_KEY_SCHEMA_VERSION, ver_bytes.as_slice())
                        .map_err(|err| StorageError::Migration(err.to_string()))?;
                }
                txn.commit()
                    .map_err(|err| StorageError::Migration(err.to_string()))?;
                current_ver = next_ver;
            }

            // Clean up temporary migration savepoint on success.
            let cleanup_txn = db
                .begin_write()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let _ = cleanup_txn.delete_persistent_savepoint(sp_id);
            cleanup_txn
                .commit()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            Ok(current_ver)
        }
    }
}

fn read_schema_version(db: &Database) -> Result<Option<u32>, StorageError> {
    let read_txn = db
        .begin_read()
        .map_err(|err| StorageError::Redb(err.to_string()))?;
    let table = match read_txn.open_table(TABLE_META) {
        Ok(t) => t,
        Err(redb::TableError::TableDoesNotExist(_)) => return Ok(None),
        Err(err) => return Err(StorageError::Redb(err.to_string())),
    };
    let Some(guard) = table
        .get(META_KEY_SCHEMA_VERSION)
        .map_err(|err| StorageError::Redb(err.to_string()))?
    else {
        return Ok(None);
    };
    let env = decode_envelope::<u32>(guard.value())?;
    Ok(Some(env.payload))
}

fn restore_migration_savepoint(db: &Database, sp_id: u64) {
    if let Ok(mut restore_txn) = db.begin_write()
        && let Ok(sp) = restore_txn.get_persistent_savepoint(sp_id)
        && restore_txn.restore_savepoint(&sp).is_ok()
    {
        let _ = restore_txn.commit();
    }
}
