//! Isolated Git worktree lane manager for parallel coding agents (`T012`, `INV-005`).

use crate::ServiceError;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Represents an isolated Git worktree lane checked out on an ephemeral branch.
#[derive(Debug, Clone)]
pub struct GitWorktreeLane {
    pub lane_id: String,
    pub branch_name: String,
    pub worktree_path: PathBuf,
    pub base_head_sha: String,
}

/// Manages creation, verification-gated merge, and cleanup of isolated Git worktrees.
pub struct GitWorktreeManager;

impl GitWorktreeManager {
    /// Captures the current `HEAD` commit SHA of `repo_root`.
    pub fn head_sha(repo_root: &Path) -> Result<String, ServiceError> {
        let output = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(repo_root)
            .output()
            .map_err(|err| {
                ServiceError::WorktreeConflict(format!("git rev-parse failed: {err}"))
            })?;
        if !output.status.success() {
            return Err(ServiceError::WorktreeConflict(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Acquires a dedicated Git worktree for `lane_id` under `worktree_base/<lane_id>`.
    pub fn acquire_lane(
        repo_root: &Path,
        worktree_base: &Path,
        lane_id: &str,
    ) -> Result<GitWorktreeLane, ServiceError> {
        std::fs::create_dir_all(worktree_base).map_err(|err| {
            ServiceError::WorktreeConflict(format!("create worktree base failed: {err}"))
        })?;
        let base_head_sha = Self::head_sha(repo_root)?;
        let sanitized: String = lane_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let branch_name = format!("axion/lane/{sanitized}");
        let worktree_path = worktree_base.join(&sanitized);

        let output = Command::new("git")
            .args([
                "worktree",
                "add",
                "-b",
                &branch_name,
                &worktree_path.display().to_string(),
                &base_head_sha,
            ])
            .current_dir(repo_root)
            .output()
            .map_err(|err| {
                ServiceError::WorktreeConflict(format!("git worktree add failed: {err}"))
            })?;

        if !output.status.success() {
            return Err(ServiceError::WorktreeConflict(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }

        Ok(GitWorktreeLane {
            lane_id: lane_id.to_string(),
            branch_name,
            worktree_path,
            base_head_sha,
        })
    }

    /// Executes `verify_cmd` inside the worktree; commits & merges into `repo_root`
    /// ONLY if `verify_cmd` exits `0`, then removes the ephemeral worktree & branch.
    pub fn verify_and_merge_lane(
        repo_root: &Path,
        lane: &GitWorktreeLane,
        verify_cmd: Option<&str>,
        commit_message: &str,
    ) -> Result<String, ServiceError> {
        if let Some(cmd) = verify_cmd {
            let status = run_shell_in_dir(cmd, &lane.worktree_path)?;
            if !status.success() {
                return Err(ServiceError::WorktreeConflict(format!(
                    "verification gate failed inside worktree {} with status {status}",
                    lane.lane_id
                )));
            }
        }

        // Stage & commit changes inside isolated lane if dirty.
        let status_out = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&lane.worktree_path)
            .output()
            .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))?;

        if !String::from_utf8_lossy(&status_out.stdout)
            .trim()
            .is_empty()
        {
            run_git(&lane.worktree_path, &["add", "-A"])?;
            run_git(
                &lane.worktree_path,
                &[
                    "-c",
                    "user.name=AXION Agent",
                    "-c",
                    "user.email=agent@axion.local",
                    "commit",
                    "-m",
                    commit_message,
                ],
            )?;
        }

        // Merge lane branch back into primary repo branch.
        let merge = Command::new("git")
            .args([
                "-c",
                "user.name=AXION Agent",
                "-c",
                "user.email=agent@axion.local",
                "merge",
                "--no-ff",
                "-m",
                &format!("Merge {}", lane.branch_name),
                &lane.branch_name,
            ])
            .current_dir(repo_root)
            .output()
            .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))?;

        if !merge.status.success() {
            let _ = Command::new("git")
                .args(["merge", "--abort"])
                .current_dir(repo_root)
                .output();
            return Err(ServiceError::WorktreeConflict(format!(
                "merge conflict merging {}: {}",
                lane.branch_name,
                String::from_utf8_lossy(&merge.stderr).trim()
            )));
        }

        let merged_sha = Self::head_sha(repo_root)?;
        Self::cleanup_lane(repo_root, lane)?;
        Ok(merged_sha)
    }

    /// Removes the ephemeral worktree directory and branch cleanly on rollback or completion.
    pub fn cleanup_lane(repo_root: &Path, lane: &GitWorktreeLane) -> Result<(), ServiceError> {
        let _ = Command::new("git")
            .args([
                "worktree",
                "remove",
                "--force",
                &lane.worktree_path.display().to_string(),
            ])
            .current_dir(repo_root)
            .output();
        let _ = Command::new("git")
            .args(["branch", "-D", &lane.branch_name])
            .current_dir(repo_root)
            .output();
        Ok(())
    }
}

fn run_git(dir: &Path, args: &[&str]) -> Result<(), ServiceError> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))?;
    if !out.status.success() {
        return Err(ServiceError::WorktreeConflict(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn run_shell_in_dir(cmd: &str, dir: &Path) -> Result<std::process::ExitStatus, ServiceError> {
    Command::new("sh")
        .args(["-c", cmd])
        .current_dir(dir)
        .status()
        .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))
}

#[cfg(windows)]
fn run_shell_in_dir(cmd: &str, dir: &Path) -> Result<std::process::ExitStatus, ServiceError> {
    Command::new("cmd")
        .args(["/C", cmd])
        .current_dir(dir)
        .status()
        .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))
}
