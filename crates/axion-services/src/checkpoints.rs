//! Transactional Workspace Checkpoints & Atomic Undo (`Feature 006`, `REQ-006-03`, `AC-006-03`).
//!
//! Captures content-addressed pre-mutation snapshots of affected workspace files inside
//! `AxionStore` (`TABLE_ARTIFACTS` + `TABLE_META`) alongside episodic `SavepointCreated`
//! events, enabling exact atomic undo of agent edits and newly created files.
//!
//! If a checkpoint record is missing, falls back to `git checkout -- .` / `git status`
//! inspection and reports any untracked files that could not be undone (`REQ-006-03` §8).

use crate::ServiceError;
use axion_core::permissions::redact_secrets;
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, Hash32, IdBytes, PermissionTier,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

const CHECKPOINT_FALLBACK_ISSUE_URL: &str = "https://github.com/0xFE1C/AXION/issues/6";

/// Pre-mutation state of one workspace file recorded in a [`WorkspaceCheckpointRecord`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSnapshotEntry {
    pub relative_path: String,
    pub existed_before: bool,
    pub artifact_hash: Option<Hash32>,
}

/// Persistent workspace checkpoint stored in `AxionStore` before a mutating agent step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceCheckpointRecord {
    pub checkpoint_id: String,
    pub session_id: IdBytes,
    pub label: String,
    pub created_at_ms: i64,
    pub git_head_sha: Option<String>,
    pub files: Vec<FileSnapshotEntry>,
}

/// Outcome returned by [`WorkspaceCheckpointManager::undo_checkpoint`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoReport {
    pub checkpoint_id: String,
    pub restored_files: Vec<String>,
    pub removed_created_files: Vec<String>,
    pub used_git_fallback: bool,
    pub warning: Option<String>,
    pub unrestorable_files: Vec<String>,
}

/// Coordinates workspace file checkpoints and atomic undo (`REQ-006-03`, `AC-006-03`).
pub struct WorkspaceCheckpointManager;

impl WorkspaceCheckpointManager {
    /// Snapshots `relative_paths` inside `workspace_root` before mutation and persists the
    /// checkpoint in `store`.
    pub fn capture_before_mutation(
        store: &AxionStore,
        session_id: IdBytes,
        workspace_root: &Path,
        label: &str,
        relative_paths: &[String],
    ) -> Result<WorkspaceCheckpointRecord, ServiceError> {
        let id_bytes = next_ulid_bytes();
        let checkpoint_id = encode_hex(&id_bytes);
        let mut files = Vec::with_capacity(relative_paths.len());

        for rel in relative_paths {
            let norm_rel = rel.replace('\\', "/");
            let full_path = workspace_root.join(&norm_rel);
            if full_path.exists() && full_path.is_file() {
                let bytes = std::fs::read(&full_path).map_err(|err| {
                    ServiceError::WorktreeConflict(format!(
                        "failed to snapshot '{}' before mutation: {err}",
                        norm_rel
                    ))
                })?;
                let hash = *blake3::hash(&bytes).as_bytes();
                let blob_key = format!("ws_blob:{}", encode_hex(&hash));
                store.put_meta(&blob_key, &bytes)?;
                files.push(FileSnapshotEntry {
                    relative_path: norm_rel,
                    existed_before: true,
                    artifact_hash: Some(hash),
                });
            } else {
                files.push(FileSnapshotEntry {
                    relative_path: norm_rel,
                    existed_before: false,
                    artifact_hash: None,
                });
            }
        }

        let git_head_sha = capture_git_head(workspace_root);
        let record = WorkspaceCheckpointRecord {
            checkpoint_id: checkpoint_id.clone(),
            session_id,
            label: label.to_string(),
            created_at_ms: now_ms(),
            git_head_sha,
            files,
        };

        store.put_meta(&checkpoint_meta_key(&checkpoint_id), &record)?;
        let mut ids = Self::list_checkpoint_ids(store, session_id)?;
        ids.push(checkpoint_id.clone());
        store.put_meta(&session_checkpoints_key(session_id), &ids)?;

        let _ = store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::SavepointCreated {
                savepoint_id: id_bytes,
                reason: label.to_string(),
            },
            token_estimate: 8,
            git_ref: record.git_head_sha.clone(),
            artifact_path: Some(checkpoint_id),
        })?;

        Ok(record)
    }

    /// Loads one checkpoint record by `checkpoint_id`.
    pub fn get_checkpoint(
        store: &AxionStore,
        checkpoint_id: &str,
    ) -> Result<Option<WorkspaceCheckpointRecord>, ServiceError> {
        Ok(store.get_meta(&checkpoint_meta_key(checkpoint_id))?)
    }

    /// Lists all checkpoint records recorded for `session_id` in chronological order.
    pub fn list_session_checkpoints(
        store: &AxionStore,
        session_id: IdBytes,
    ) -> Result<Vec<WorkspaceCheckpointRecord>, ServiceError> {
        let ids = Self::list_checkpoint_ids(store, session_id)?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(cp) = Self::get_checkpoint(store, &id)? {
                out.push(cp);
            }
        }
        Ok(out)
    }

    /// Links an existing checkpoint ID list into a forked session (`AC-006-03`).
    pub fn clone_checkpoint_refs_for_fork(
        store: &AxionStore,
        source_session_id: IdBytes,
        target_session_id: IdBytes,
    ) -> Result<Vec<String>, ServiceError> {
        let ids = Self::list_checkpoint_ids(store, source_session_id)?;
        store.put_meta(&session_checkpoints_key(target_session_id), &ids)?;
        Ok(ids)
    }

    /// Restores workspace files to the exact pre-mutation state captured in `checkpoint_id`.
    ///
    /// Per `REQ-006-03` §8: if the checkpoint record is missing, falls back to `git status`
    /// and `git checkout -- .`, warning clearly about any untracked/unrestorable files.
    pub fn undo_checkpoint(
        store: &AxionStore,
        workspace_root: &Path,
        checkpoint_id: &str,
    ) -> Result<UndoReport, ServiceError> {
        let Some(cp) = Self::get_checkpoint(store, checkpoint_id)? else {
            return Self::fallback_git_undo(store, workspace_root, checkpoint_id);
        };

        let mut restored_files = Vec::new();
        let mut removed_created_files = Vec::new();

        for entry in &cp.files {
            let full_path = workspace_root.join(&entry.relative_path);
            if entry.existed_before {
                let hash = entry.artifact_hash.ok_or_else(|| {
                    ServiceError::WorktreeConflict(format!(
                        "checkpoint '{}' missing content hash for '{}'",
                        checkpoint_id, entry.relative_path
                    ))
                })?;
                let blob_key = format!("ws_blob:{}", encode_hex(&hash));
                let bytes = store.get_meta::<Vec<u8>>(&blob_key)?.ok_or_else(|| {
                    ServiceError::WorktreeConflict(format!(
                        "checkpoint artifact bytes missing for '{}'",
                        entry.relative_path
                    ))
                })?;
                if let Some(parent) = full_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|err| {
                        ServiceError::WorktreeConflict(format!(
                            "failed recreating parent dir for '{}': {err}",
                            entry.relative_path
                        ))
                    })?;
                }
                std::fs::write(&full_path, bytes).map_err(|err| {
                    ServiceError::WorktreeConflict(format!(
                        "failed restoring '{}': {err}",
                        entry.relative_path
                    ))
                })?;
                restored_files.push(entry.relative_path.clone());
            } else if full_path.exists() {
                std::fs::remove_file(&full_path).map_err(|err| {
                    ServiceError::WorktreeConflict(format!(
                        "failed removing newly created file '{}': {err}",
                        entry.relative_path
                    ))
                })?;
                removed_created_files.push(entry.relative_path.clone());
            }
        }

        let sp_id = decode_hex_16(checkpoint_id).unwrap_or_else(next_ulid_bytes);
        let _ = store.append_event(EpisodicEventRecord {
            session_id: cp.session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::SavepointRestored {
                savepoint_id: sp_id,
                reason: format!("undo checkpoint {checkpoint_id}"),
            },
            token_estimate: 8,
            git_ref: cp.git_head_sha.clone(),
            artifact_path: Some(checkpoint_id.to_string()),
        })?;

        store.append_audit_log(
            Some(cp.session_id),
            "workspace-checkpoint",
            "checkpoint_undo",
            PermissionTier::WorkspaceWrite,
            "restored",
            &redact_secrets(
                &serde_json::json!({
                    "checkpoint_id": checkpoint_id,
                    "restored_files": restored_files,
                    "removed_created_files": removed_created_files,
                })
                .to_string(),
            ),
        )?;

        Ok(UndoReport {
            checkpoint_id: checkpoint_id.to_string(),
            restored_files,
            removed_created_files,
            used_git_fallback: false,
            warning: None,
            unrestorable_files: Vec::new(),
        })
    }

    fn fallback_git_undo(
        store: &AxionStore,
        workspace_root: &Path,
        checkpoint_id: &str,
    ) -> Result<UndoReport, ServiceError> {
        let status_out = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(workspace_root)
            .output()
            .map_err(|err| {
                ServiceError::WorktreeConflict(format!(
                    "checkpoint '{checkpoint_id}' missing and git fallback failed: {err}"
                ))
            })?;

        let mut tracked_modified = Vec::new();
        let mut untracked = Vec::new();
        for line in String::from_utf8_lossy(&status_out.stdout).lines() {
            if line.len() < 4 {
                continue;
            }
            let code = &line[..2];
            let path = line[3..].trim().to_string();
            if code == "??" {
                untracked.push(path);
            } else {
                tracked_modified.push(path);
            }
        }

        if !tracked_modified.is_empty() {
            let checkout = Command::new("git")
                .args(["checkout", "--", "."])
                .current_dir(workspace_root)
                .output()
                .map_err(|err| {
                    ServiceError::WorktreeConflict(format!("git checkout fallback failed: {err}"))
                })?;
            if !checkout.status.success() {
                return Err(ServiceError::WorktreeConflict(
                    String::from_utf8_lossy(&checkout.stderr).trim().to_string(),
                ));
            }
        }

        let warning = format!(
            "Checkpoint '{checkpoint_id}' was missing; restored {} tracked file(s) from git. {} untracked file(s) could not be automatically undone. Tracked under {CHECKPOINT_FALLBACK_ISSUE_URL}",
            tracked_modified.len(),
            untracked.len()
        );

        store.append_audit_log(
            None,
            "workspace-checkpoint",
            "checkpoint_undo_git_fallback",
            PermissionTier::WorkspaceWrite,
            "fallback",
            &redact_secrets(
                &serde_json::json!({
                    "checkpoint_id": checkpoint_id,
                    "restored_files": tracked_modified,
                    "unrestorable_files": untracked,
                    "warning": warning,
                })
                .to_string(),
            ),
        )?;

        Ok(UndoReport {
            checkpoint_id: checkpoint_id.to_string(),
            restored_files: tracked_modified,
            removed_created_files: Vec::new(),
            used_git_fallback: true,
            warning: Some(warning),
            unrestorable_files: untracked,
        })
    }

    /// Lists all persisted workspace checkpoint IDs for `session_id`.
    pub fn list_checkpoint_ids(
        store: &AxionStore,
        session_id: IdBytes,
    ) -> Result<Vec<String>, ServiceError> {
        Ok(store
            .get_meta::<Vec<String>>(&session_checkpoints_key(session_id))?
            .unwrap_or_default())
    }
}

fn checkpoint_meta_key(checkpoint_id: &str) -> String {
    format!("ws_checkpoint:{checkpoint_id}")
}

fn session_checkpoints_key(session_id: IdBytes) -> String {
    format!("ws_checkpoints:{}", encode_hex(&session_id))
}

fn capture_git_head(workspace_root: &Path) -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(workspace_root)
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn decode_hex_16(hex: &str) -> Option<IdBytes> {
    if hex.len() != 32 {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (i, slot) in bytes.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}
