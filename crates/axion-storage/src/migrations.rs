//! ACID `redb` table bootstrap & forward-only schema migration runner with mandatory
//! pre-migration file backups and explicit restore error propagation (REQ-003-01, R10, S-07).

use crate::StorageError;
use crate::codec::{decode_envelope, encode_envelope};
use crate::schema::{
    CURRENT_SCHEMA_VERSION, IDX_CODEGRAPH_BY_FILE, IDX_CODEGRAPH_BY_SYMBOL, IDX_DOCGRAPH_BY_PATH,
    IDX_EVENT_SEARCH, IDX_MEMORY_BY_TAG, IDX_MEMORY_BY_WORKSPACE, IDX_SAVEPOINTS_BY_RUN,
    IDX_SESSIONS_BY_WORKSPACE, MigrationStep, TABLE_AGENT_MAILBOX, TABLE_APPROVAL_QUEUE,
    TABLE_ARTIFACT_INDEX, TABLE_AUDIT_LOG, TABLE_AUTOMATION_RUNS, TABLE_AUTOMATIONS,
    TABLE_BLACKBOARD, TABLE_CODEGRAPH_EDGES, TABLE_CODEGRAPH_FILE_HASHES, TABLE_CODEGRAPH_NODES,
    TABLE_DAG_EDGES, TABLE_DAG_NODES, TABLE_DAG_RUNS, TABLE_DOCGRAPH_NODES, TABLE_EVENTS,
    TABLE_MESSAGE_VIEWS, TABLE_META, TABLE_MODELS, TABLE_PROVIDERS, TABLE_ROLE_ROUTING,
    TABLE_RUNTIME_DEVICES, TABLE_SAVEPOINTS, TABLE_SEMANTIC_MEMORY, TABLE_SESSIONS,
    TABLE_SKILLS_AND_PROCEDURES, TABLE_STATE_CHECKPOINTS, TABLE_TEAM_RUNS, TABLE_WORKSPACES,
};
use redb::{Database, WriteTransaction};
use std::path::{Path, PathBuf};

/// Key under [`TABLE_META`] holding the current schema version (`Envelope<u32>`).
pub const META_KEY_SCHEMA_VERSION: &str = "schema_version";

/// Key under [`TABLE_META`] holding the installation ULID (`Envelope<[u8; 16]>`).
pub const META_KEY_INSTALLATION_ID: &str = "installation_id";

/// Key under [`TABLE_META`] holding [`crate::schema::OnboardingStateRecord`].
pub const META_KEY_ONBOARDING_STATE: &str = "onboarding_state";

/// Key under [`TABLE_META`] recording the latest pre-migration backup file path.
pub const META_KEY_LAST_MIGRATION_BACKUP: &str = "last_migration_backup";

/// Outcome returned when bootstrapping or migrating a database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub from_version: Option<u32>,
    pub to_version: u32,
    pub backup_path: Option<PathBuf>,
}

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
    let _ = write_txn.open_table(TABLE_MESSAGE_VIEWS).map_err(map_err)?;
    let _ = write_txn
        .open_table(TABLE_ARTIFACT_INDEX)
        .map_err(map_err)?;
    let _ = write_txn
        .open_multimap_table(IDX_EVENT_SEARCH)
        .map_err(map_err)?;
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

/// Creates a synced file-level backup of `db_path` prior to running forward migrations (REQ-003-01).
///
/// If backup creation fails for any reason, migration MUST abort without modifying the database.
pub fn create_migration_backup(
    db_path: &Path,
    from_version: u32,
    backup_dir: Option<&Path>,
) -> Result<PathBuf, StorageError> {
    if !db_path.is_file() {
        return Err(StorageError::Migration(format!(
            "cannot back up missing database file {}",
            db_path.display()
        )));
    }

    let file_name = db_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("axion.redb");
    let target_dir = backup_dir
        .map(PathBuf::from)
        .or_else(|| db_path.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    let backup_name = format!("{file_name}.bak-v{from_version}-{}", crate::now_ms());
    let backup_path = target_dir.join(backup_name);

    let mut src = std::fs::File::open(db_path).map_err(|err| {
        StorageError::Migration(format!(
            "pre-migration backup open source {} failed (migration aborted, database untouched): {err}",
            db_path.display()
        ))
    })?;
    let mut dst = std::fs::File::create(&backup_path).map_err(|err| {
        StorageError::Migration(format!(
            "pre-migration backup to {} failed (migration aborted, database untouched): {err}",
            backup_path.display()
        ))
    })?;
    if let Err(err) = std::io::copy(&mut src, &mut dst) {
        drop(dst);
        let _ = std::fs::remove_file(&backup_path);
        return Err(StorageError::Migration(format!(
            "pre-migration backup write to {} failed (migration aborted, database untouched): {err}",
            backup_path.display()
        )));
    }

    // Flush copied backup file on the writable handle (required by Windows FlushFileBuffers).
    dst.sync_all().map_err(|err| {
        StorageError::Migration(format!(
            "pre-migration backup fsync failed ({}): {err}",
            backup_path.display()
        ))
    })?;

    Ok(backup_path)
}

/// Bootstraps a new database or runs forward-only migrations to [`CURRENT_SCHEMA_VERSION`].
pub fn bootstrap_and_migrate(
    db: &Database,
    steps: &[Box<dyn MigrationStep>],
) -> Result<u32, StorageError> {
    let report = bootstrap_and_migrate_at(None, db, CURRENT_SCHEMA_VERSION, steps, None)?;
    Ok(report.to_version)
}

/// Bootstraps a new database or migrates an existing database to `target_version`.
///
/// Guarantees per REQ-003-01 / AC-003-01:
/// 1. When `db_path` is provided and migration is needed, creates a synced file backup BEFORE any
///    mutation; if backup fails, aborts cleanly without touching the database.
/// 2. Guards every forward migration chain with a `redb::Savepoint`.
/// 3. On failure, restores the savepoint and propagates any restore failure explicitly (never
///    swallowing restore errors as in R00 §8).
pub fn bootstrap_and_migrate_at(
    db_path: Option<&Path>,
    db: &Database,
    target_version: u32,
    steps: &[Box<dyn MigrationStep>],
    backup_dir: Option<&Path>,
) -> Result<MigrationReport, StorageError> {
    bootstrap_and_migrate_with_backup(db_path, db, target_version, steps, backup_dir, None)
}

/// Bootstraps or migrates `db` to `target_version`, optionally reusing a pre-created synced file
/// backup taken while the `redb` file handle was closed (required on Windows where `redb` holds a
/// mandatory exclusive file lock).
pub fn bootstrap_and_migrate_with_backup(
    db_path: Option<&Path>,
    db: &Database,
    target_version: u32,
    steps: &[Box<dyn MigrationStep>],
    backup_dir: Option<&Path>,
    pre_created_backup: Option<PathBuf>,
) -> Result<MigrationReport, StorageError> {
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
                let ver_bytes = encode_envelope(&target_version)?;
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
                schema_version = target_version,
                "Initialized fresh AXION redb schema"
            );
            Ok(MigrationReport {
                from_version: None,
                to_version: target_version,
                backup_path: None,
            })
        }
        Some(ver) if ver == target_version => {
            let write_txn = db
                .begin_write()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            initialize_all_tables(&write_txn)?;
            write_txn
                .commit()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            Ok(MigrationReport {
                from_version: Some(ver),
                to_version: ver,
                backup_path: None,
            })
        }
        Some(ver) if ver > target_version => Err(StorageError::Migration(format!(
            "database schema version {ver} is newer than supported version {target_version}"
        ))),
        Some(initial_ver) => {
            // Mandatory pre-migration file backup before opening any write transaction (REQ-003-01).
            let backup_path = match pre_created_backup {
                Some(path) => Some(path),
                None => match db_path {
                    Some(path) => Some(create_migration_backup(path, initial_ver, backup_dir)?),
                    None => None,
                },
            };

            let sp_txn = db
                .begin_write()
                .map_err(|err| StorageError::Migration(err.to_string()))?;
            let sp_id = sp_txn
                .persistent_savepoint()
                .map_err(|err| StorageError::Migration(err.to_string()))?;
            sp_txn
                .commit()
                .map_err(|err| StorageError::Migration(err.to_string()))?;

            let mut current_ver = initial_ver;
            while current_ver < target_version {
                let Some(step) = steps.iter().find(|s| s.source_version() == current_ver) else {
                    let restore_res = restore_migration_savepoint(db, sp_id);
                    return Err(format_migration_failure(
                        format!(
                            "missing migration step from version {current_ver} to {target_version}"
                        ),
                        restore_res,
                        backup_path.as_deref(),
                    ));
                };

                let txn = db
                    .begin_write()
                    .map_err(|err| StorageError::Migration(err.to_string()))?;
                if let Err(err) = step.apply(&txn) {
                    drop(txn);
                    let restore_res = restore_migration_savepoint(db, sp_id);
                    return Err(format_migration_failure(
                        format!(
                            "migration {}->{} ({}) failed: {err}",
                            step.source_version(),
                            step.target_version(),
                            step.description()
                        ),
                        restore_res,
                        backup_path.as_deref(),
                    ));
                }
                let next_ver = step.target_version();
                let ver_bytes = encode_envelope(&next_ver)?;
                {
                    let mut meta = txn
                        .open_table(TABLE_META)
                        .map_err(|err| StorageError::Migration(err.to_string()))?;
                    meta.insert(META_KEY_SCHEMA_VERSION, ver_bytes.as_slice())
                        .map_err(|err| StorageError::Migration(err.to_string()))?;
                    if let Some(ref bp) = backup_path {
                        let bp_bytes = encode_envelope(&bp.to_string_lossy().to_string())?;
                        meta.insert(META_KEY_LAST_MIGRATION_BACKUP, bp_bytes.as_slice())
                            .map_err(|err| StorageError::Migration(err.to_string()))?;
                    }
                }
                if let Err(err) = txn.commit() {
                    let restore_res = restore_migration_savepoint(db, sp_id);
                    return Err(format_migration_failure(
                        format!("migration commit to v{next_ver} failed: {err}"),
                        restore_res,
                        backup_path.as_deref(),
                    ));
                }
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

            Ok(MigrationReport {
                from_version: Some(initial_ver),
                to_version: current_ver,
                backup_path,
            })
        }
    }
}

fn format_migration_failure(
    reason: String,
    restore_res: Result<(), StorageError>,
    backup_path: Option<&Path>,
) -> StorageError {
    let backup_note = backup_path
        .map(|p| format!("; backup preserved at {}", p.display()))
        .unwrap_or_default();
    match restore_res {
        Ok(()) => StorageError::Migration(format!(
            "{reason} (rolled back to pre-migration savepoint{backup_note})"
        )),
        Err(restore_err) => StorageError::Migration(format!(
            "{reason}; savepoint rollback also failed: {restore_err}{backup_note}"
        )),
    }
}

/// Reads the current persisted schema version (`TABLE_META["schema_version"]`) if present.
pub fn read_schema_version(db: &Database) -> Result<Option<u32>, StorageError> {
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

fn restore_migration_savepoint(db: &Database, sp_id: u64) -> Result<(), StorageError> {
    let mut restore_txn = db
        .begin_write()
        .map_err(|err| StorageError::Migration(format!("begin restore write txn: {err}")))?;
    let sp = restore_txn.get_persistent_savepoint(sp_id).map_err(|err| {
        StorageError::Migration(format!("fetch migration savepoint {sp_id}: {err}"))
    })?;
    restore_txn.restore_savepoint(&sp).map_err(|err| {
        StorageError::Migration(format!("restore migration savepoint {sp_id}: {err}"))
    })?;
    restore_txn
        .commit()
        .map_err(|err| StorageError::Migration(format!("commit migration rollback: {err}")))?;
    Ok(())
}
