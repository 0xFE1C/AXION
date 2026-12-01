//! Persistent `redb::Savepoint` rollback engine enforcing `INV-004`, `INV-009`, and `PIT-006`.

use crate::StorageError;
use crate::codec::{decode_envelope, encode_envelope};
use crate::schema::{
    AuditLogRecord, IDX_SAVEPOINTS_BY_RUN, IdBytes, PermissionTier, SavepointBoundary,
    SavepointContract, SavepointRecord, TABLE_AUDIT_LOG, TABLE_SAVEPOINTS,
};
use crate::store::{AxionStore, now_ms};
use redb::ReadableTable;

impl SavepointContract for AxionStore {
    type Error = StorageError;

    fn create_savepoint(
        &self,
        boundary: SavepointBoundary,
        run_id: IdBytes,
        node_id: &str,
        git_head_sha: Option<String>,
        label: &str,
    ) -> Result<SavepointRecord, Self::Error> {
        let _write_guard = self.lock_writer();

        // Step 1: Capture persistent savepoint representing exact pre-mutation committed state.
        let sp_txn = self
            .database()
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let redb_sp_id = sp_txn
            .persistent_savepoint()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        sp_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;

        // Step 2: Persist savepoint metadata and audit trail.
        let record = SavepointRecord {
            savepoint_record_id: crate::next_ulid_bytes(),
            run_id,
            node_id: node_id.to_string(),
            redb_persistent_savepoint_id: redb_sp_id,
            git_head_sha,
            label: format!("{boundary:?}: {label}"),
            created_at_ms: now_ms(),
            restored_at_ms: None,
        };

        let meta_txn = self
            .database()
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut sp_table = meta_txn
                .open_table(TABLE_SAVEPOINTS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let encoded = encode_envelope(&record)?;
            sp_table
                .insert(record.savepoint_record_id, encoded.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;

            let mut sp_idx = meta_txn
                .open_multimap_table(IDX_SAVEPOINTS_BY_RUN)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            sp_idx
                .insert(run_id, record.savepoint_record_id)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        Self::append_audit_in_txn(
            &meta_txn,
            None,
            "axion-storage",
            "savepoint_created",
            PermissionTier::WorkspaceWrite,
            "ok",
            &format!(
                "{{\"node_id\":\"{}\",\"redb_savepoint_id\":{}}}",
                node_id, redb_sp_id
            ),
        )?;
        meta_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;

        Ok(record)
    }

    fn restore_savepoint(&self, savepoint_record_id: IdBytes) -> Result<(), Self::Error> {
        let _write_guard = self.lock_writer();

        // Snapshot target savepoint record AND all existing audit entries before restoring,
        // so `TABLE_AUDIT_LOG` remains strictly monotonic and lossless across rollback (PIT-006).
        let (mut record, preserved_audit_logs): (SavepointRecord, Vec<AuditLogRecord>) = {
            let read_txn = self
                .database()
                .begin_read()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let sp_table = read_txn
                .open_table(TABLE_SAVEPOINTS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let Some(guard) = sp_table
                .get(savepoint_record_id)
                .map_err(|err| StorageError::Redb(err.to_string()))?
            else {
                return Err(StorageError::SavepointNotFound(format!(
                    "savepoint_record_id {:x?}",
                    savepoint_record_id
                )));
            };
            let rec = decode_envelope::<SavepointRecord>(guard.value())?.payload;

            let audit_table = read_txn
                .open_table(TABLE_AUDIT_LOG)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let mut logs = Vec::new();
            for entry in audit_table
                .iter()
                .map_err(|err| StorageError::Redb(err.to_string()))?
            {
                let (_, val) = entry.map_err(|err| StorageError::Redb(err.to_string()))?;
                logs.push(decode_envelope::<AuditLogRecord>(val.value())?.payload);
            }
            (rec, logs)
        };

        // Step 1: Atomic redb rollback to persistent savepoint.
        let mut restore_txn = self
            .database()
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let savepoint = restore_txn
            .get_persistent_savepoint(record.redb_persistent_savepoint_id)
            .map_err(|err| {
                StorageError::SavepointNotFound(format!(
                    "redb persistent savepoint {}: {err}",
                    record.redb_persistent_savepoint_id
                ))
            })?;
        restore_txn
            .restore_savepoint(&savepoint)
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        restore_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;

        // Step 2: Re-persist preserved audit logs + SavepointRestored marker + updated SavepointRecord.
        record.restored_at_ms = Some(now_ms());
        let followup_txn = self
            .database()
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        {
            let mut audit_table = followup_txn
                .open_table(TABLE_AUDIT_LOG)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            for log in preserved_audit_logs {
                let bytes = encode_envelope(&log)?;
                audit_table
                    .insert(log.seq, bytes.as_slice())
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
            }

            let mut sp_table = followup_txn
                .open_table(TABLE_SAVEPOINTS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let rec_bytes = encode_envelope(&record)?;
            sp_table
                .insert(record.savepoint_record_id, rec_bytes.as_slice())
                .map_err(|err| StorageError::Redb(err.to_string()))?;

            let mut sp_idx = followup_txn
                .open_multimap_table(IDX_SAVEPOINTS_BY_RUN)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            sp_idx
                .insert(record.run_id, record.savepoint_record_id)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
        }
        Self::append_audit_in_txn(
            &followup_txn,
            None,
            "axion-storage",
            "savepoint_restored",
            PermissionTier::WorkspaceWrite,
            "ok",
            &format!(
                "{{\"node_id\":\"{}\",\"redb_savepoint_id\":{}}}",
                record.node_id, record.redb_persistent_savepoint_id
            ),
        )?;
        followup_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;

        Ok(())
    }

    fn prune_completed_savepoints(&self, run_id: IdBytes) -> Result<usize, Self::Error> {
        let _write_guard = self.lock_writer();

        let sp_ids: Vec<(IdBytes, u64)> = {
            let read_txn = self
                .database()
                .begin_read()
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let idx = read_txn
                .open_multimap_table(IDX_SAVEPOINTS_BY_RUN)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let sp_table = read_txn
                .open_table(TABLE_SAVEPOINTS)
                .map_err(|err| StorageError::Redb(err.to_string()))?;
            let mut results = Vec::new();
            for entry in idx
                .get(run_id)
                .map_err(|err| StorageError::Redb(err.to_string()))?
            {
                let rec_id = entry
                    .map_err(|err| StorageError::Redb(err.to_string()))?
                    .value();
                if let Some(guard) = sp_table
                    .get(rec_id)
                    .map_err(|err| StorageError::Redb(err.to_string()))?
                {
                    let rec = decode_envelope::<SavepointRecord>(guard.value())?.payload;
                    results.push((rec_id, rec.redb_persistent_savepoint_id));
                }
            }
            results
        };

        if sp_ids.is_empty() {
            return Ok(0);
        }

        let write_txn = self
            .database()
            .begin_write()
            .map_err(|err| StorageError::Redb(err.to_string()))?;
        let mut pruned = 0usize;
        for (rec_id, redb_sp_id) in sp_ids {
            let _ = write_txn.delete_persistent_savepoint(redb_sp_id);
            {
                let mut sp_table = write_txn
                    .open_table(TABLE_SAVEPOINTS)
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
                let _ = sp_table.remove(rec_id);
                let mut idx = write_txn
                    .open_multimap_table(IDX_SAVEPOINTS_BY_RUN)
                    .map_err(|err| StorageError::Redb(err.to_string()))?;
                let _ = idx.remove(run_id, rec_id);
            }
            pruned += 1;
        }
        write_txn
            .commit()
            .map_err(|err| StorageError::Redb(err.to_string()))?;

        Ok(pruned)
    }
}
