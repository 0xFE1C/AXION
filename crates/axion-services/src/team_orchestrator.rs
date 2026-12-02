//! Feature 014 (`014-agent-teams`): Multi-agent team definitions (role, goal, tools, model),
//! sequential/parallel/supervisor orchestration, isolated per-agent Git worktrees with mandatory
//! human merge review and explicit conflict surfacing, human checkpoints, per-team USD/token
//! budget caps, and agent crash isolation (`REQ-014-01`..`03`, `AC-014-01`..`04`, `NFR-014-01`..`04`).

use crate::ServiceError;
use crate::teams::AgentTeamCoordinator;
use crate::worktree::{GitWorktreeLane, GitWorktreeManager};
use axion_storage::schema::{
    AgentRole, ApprovalRecord, ApprovalStatus, IdBytes, MailboxMessageKind, PermissionTier,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Supported multi-agent orchestration patterns (`REQ-014-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "pattern", rename_all = "snake_case")]
pub enum OrchestrationPattern {
    Sequential,
    Parallel,
    Supervisor { supervisor_agent_id: String },
}

/// Per-agent specification inside a team (`REQ-014-01`, `AC-014-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamAgentSpec {
    pub agent_id: String,
    pub role: AgentRole,
    pub goal: String,
    pub tools: Vec<String>,
    pub model_id: String,
    pub fallback_model_id: Option<String>,
}

/// Per-team cost and token cap (`REQ-014-03`, `NFR-014-02`, `REQ-014-03` §8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBudgetCap {
    /// Optional USD cap. When `None` (cost accounting unavailable), `max_tokens` conservative cap
    /// is enforced and token counts are displayed (`REQ-014-03` §8).
    pub max_usd: Option<f64>,
    pub max_tokens: u64,
}

/// Complete saved team definition (`REQ-014-01`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamDefinition {
    pub team_id: String,
    pub name: String,
    pub pattern: OrchestrationPattern,
    pub agents: Vec<TeamAgentSpec>,
    pub budget_cap: TeamBudgetCap,
    pub require_human_checkpoint: bool,
}

/// Explicit fallback substitution recorded when a requested model or tool is unavailable
/// (`REQ-014-01` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamSubstitution {
    pub agent_id: String,
    pub kind: String, // "model" | "tool"
    pub requested: String,
    pub substituted: String,
    pub reason: String,
}

/// Validated & resolved team ready to execute, including any visible fallback substitutions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedTeamDefinition {
    pub definition: TeamDefinition,
    pub substitutions: Vec<TeamSubstitution>,
}

/// Validates a [`TeamDefinition`] and applies explicit fallback substitutions for unavailable
/// models or tools (`REQ-014-01`, `REQ-014-01` §8, `AC-014-01`).
pub fn validate_and_resolve_team(
    def: &TeamDefinition,
    available_models: &BTreeSet<String>,
    available_tools: &BTreeSet<String>,
    default_fallback_model: &str,
) -> Result<ResolvedTeamDefinition, ServiceError> {
    if def.name.trim().is_empty() || def.agents.is_empty() {
        return Err(ServiceError::HookDenied(
            "Team definition requires a name and at least one agent.".to_string(),
        ));
    }

    let mut seen_ids = BTreeSet::new();
    let mut resolved = def.clone();
    let mut substitutions = Vec::new();

    for agent in &mut resolved.agents {
        if agent.agent_id.trim().is_empty() || agent.goal.trim().is_empty() {
            return Err(ServiceError::HookDenied(format!(
                "Agent '{}' must declare a non-empty id and goal.",
                agent.agent_id
            )));
        }
        if !seen_ids.insert(agent.agent_id.clone()) {
            return Err(ServiceError::HookDenied(format!(
                "Duplicate agent_id '{}' in team definition.",
                agent.agent_id
            )));
        }
        if agent.tools.is_empty() {
            return Err(ServiceError::HookDenied(format!(
                "Agent '{}' must declare at least one tool.",
                agent.agent_id
            )));
        }

        // Model substitution (`REQ-014-01` §8).
        if !available_models.contains(&agent.model_id) {
            let sub = agent
                .fallback_model_id
                .clone()
                .filter(|m| available_models.contains(m))
                .unwrap_or_else(|| default_fallback_model.to_string());
            substitutions.push(TeamSubstitution {
                agent_id: agent.agent_id.clone(),
                kind: "model".to_string(),
                requested: agent.model_id.clone(),
                substituted: sub.clone(),
                reason: format!(
                    "Requested model '{}' unavailable; substituted '{}' in team view.",
                    agent.model_id, sub
                ),
            });
            agent.model_id = sub;
        }

        // Tool substitution (`REQ-014-01` §8).
        let mut resolved_tools = Vec::with_capacity(agent.tools.len());
        for tool in &agent.tools {
            if available_tools.contains(tool) {
                resolved_tools.push(tool.clone());
            } else {
                let fallback_tool = "fs_read".to_string();
                substitutions.push(TeamSubstitution {
                    agent_id: agent.agent_id.clone(),
                    kind: "tool".to_string(),
                    requested: tool.clone(),
                    substituted: fallback_tool.clone(),
                    reason: format!(
                        "Requested tool '{tool}' unavailable; substituted '{fallback_tool}'."
                    ),
                });
                resolved_tools.push(fallback_tool);
            }
        }
        agent.tools = resolved_tools;
    }

    if let OrchestrationPattern::Supervisor {
        ref supervisor_agent_id,
    } = resolved.pattern
        && !seen_ids.contains(supervisor_agent_id)
    {
        return Err(ServiceError::HookDenied(format!(
            "Supervisor agent_id '{supervisor_agent_id}' is not present in team agents."
        )));
    }

    Ok(ResolvedTeamDefinition {
        definition: resolved,
        substitutions,
    })
}

/// Execution mode for agent workspace writes (`REQ-014-02`, `REQ-014-02` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum WorkspaceIsolationMode {
    IsolatedGitWorktrees,
    /// Non-git workspace fallback: serialize writes safely and show warning (`REQ-014-02` §8).
    SerializedNonGitFallback {
        warning: String,
    },
}

/// Detects whether a workspace supports isolated git worktrees or requires serialized fallback.
#[must_use]
pub fn detect_workspace_isolation(workspace_root: &Path) -> WorkspaceIsolationMode {
    if workspace_root.join(".git").exists() {
        WorkspaceIsolationMode::IsolatedGitWorktrees
    } else {
        WorkspaceIsolationMode::SerializedNonGitFallback {
            warning: "Workspace is not a Git repository; parallel worktrees unavailable — serializing agent writes safely.".to_string(),
        }
    }
}

/// Pending human merge review ticket produced by an isolated agent worktree (`REQ-014-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeReviewTicket {
    pub ticket_id: String,
    pub agent_id: String,
    pub branch_name: String,
    pub worktree_path: PathBuf,
    pub changed_files: Vec<String>,
    pub commit_message: String,
    pub status: String, // "pending_review" | "merged" | "conflict_surfaced" | "rejected"
}

/// Outcome of reviewing and merging a [`MergeReviewTicket`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MergeDecisionOutcome {
    Merged {
        merged_sha: String,
    },
    /// Conflicts are surfaced explicitly and NEVER silently auto-resolved (`NFR-014-04`).
    ConflictSurfaced {
        branch_name: String,
        reason: String,
    },
    Rejected {
        branch_name: String,
    },
}

/// Per-agent runtime execution report in the live team view (`REQ-014-03`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentExecutionStatus {
    pub agent_id: String,
    pub role: AgentRole,
    pub state: String, // "pending" | "running" | "completed" | "failed_isolated" | "stopped_budget"
    pub worktree_path: Option<PathBuf>,
    pub tokens_used: u64,
    pub cost_usd: Option<f64>,
    pub error: Option<String>,
}

/// Human checkpoint record shown in the live team view (`REQ-014-03`, `AC-014-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanCheckpoint {
    pub checkpoint_id: String,
    pub title: String,
    pub approved: bool,
    pub reviewer_note: String,
}

/// Live team view snapshot (`REQ-014-03`, `AC-014-03`, `AC-014-04`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveTeamViewSnapshot {
    pub team_id: String,
    pub team_name: String,
    pub pattern: OrchestrationPattern,
    pub isolation_mode: WorkspaceIsolationMode,
    pub overall_status: String, // "running" | "awaiting_review" | "completed" | "budget_exhausted"
    pub total_tokens: u64,
    pub total_cost_usd: Option<f64>,
    pub budget_cap: TeamBudgetCap,
    pub budget_display_label: String,
    pub substitutions: Vec<TeamSubstitution>,
    pub agents: Vec<AgentExecutionStatus>,
    pub messages: Vec<String>,
    pub checkpoints: Vec<HumanCheckpoint>,
    pub merge_tickets: Vec<MergeReviewTicket>,
}

/// Planned file edit + cost accounting for a single deterministic agent task.
#[derive(Debug, Clone)]
pub struct AgentWorkUnit {
    pub agent_id: String,
    pub role: AgentRole,
    pub relative_file: String,
    pub file_contents: String,
    pub commit_message: String,
    pub summary_message: String,
    pub tokens_used: u64,
    /// `None` simulates unavailable USD cost accounting (`REQ-014-03` §8 conservative token cap).
    pub cost_usd: Option<f64>,
    /// When `true`, simulates an agent panic inside its isolated task (`NFR-014-03`).
    pub simulate_crash: bool,
}

/// Multi-agent team orchestrator enforcing worktree isolation, mandatory merge review, human
/// checkpoints, USD/token budget caps, and crash isolation (`Feature 014`).
pub struct TeamOrchestrator;

impl TeamOrchestrator {
    /// Runs an agent team across isolated Git worktrees (or serialized non-git fallback),
    /// collecting merge tickets WITHOUT merging until explicit human review (`AC-014-02`,
    /// `AC-014-03`, `AC-014-04`, `NFR-014-01`..`03`).
    #[allow(clippy::too_many_arguments)]
    pub async fn run_team(
        store: &AxionStore,
        session_id: IdBytes,
        workspace_root: &Path,
        worktree_base: &Path,
        resolved: &ResolvedTeamDefinition,
        work_units: Vec<AgentWorkUnit>,
        checkpoint_approved: bool,
    ) -> Result<(LiveTeamViewSnapshot, Vec<GitWorktreeLane>), ServiceError> {
        let def = &resolved.definition;
        let isolation = detect_workspace_isolation(workspace_root);
        let roles: Vec<AgentRole> = def.agents.iter().map(|a| a.role).collect();
        let dag_run_id = next_ulid_bytes();
        let team_rec =
            AgentTeamCoordinator::start_team_run(store, session_id, dag_run_id, roles, 3)?;

        let mut total_tokens = 0u64;
        let mut total_cost_usd = def.budget_cap.max_usd.map(|_| 0.0f64);
        let mut budget_exhausted = false;
        let mut agent_statuses = Vec::new();
        let mut messages = Vec::new();
        let mut checkpoints = Vec::new();
        let mut merge_tickets = Vec::new();
        let mut active_lanes = Vec::new();

        // Honor human checkpoint before coding/merge stage if configured (`REQ-014-03`, `AC-014-04`).
        if def.require_human_checkpoint {
            let cp = HumanCheckpoint {
                checkpoint_id: format!("cp-{}", def.team_id),
                title: format!("Approve execution plan for team '{}'", def.name),
                approved: checkpoint_approved,
                reviewer_note: if checkpoint_approved {
                    "Approved by product owner".to_string()
                } else {
                    "Paused awaiting human checkpoint approval".to_string()
                },
            };
            let approval = ApprovalRecord {
                approval_id: next_ulid_bytes(),
                session_id,
                dag_run_id: Some(dag_run_id),
                dag_node_id: Some(cp.checkpoint_id.clone()),
                title: cp.title.clone(),
                risk_summary: format!("Team '{}' ({:?})", def.name, def.pattern),
                requested_action_json: json!({
                    "team_id": def.team_id,
                    "checkpoint_id": cp.checkpoint_id
                })
                .to_string(),
                required_tier: PermissionTier::WorkspaceWrite,
                status: if checkpoint_approved {
                    ApprovalStatus::ApprovedOnce
                } else {
                    ApprovalStatus::Pending
                },
                created_at_ms: now_ms(),
                resolved_at_ms: checkpoint_approved.then(now_ms),
            };
            store.upsert_approval(&approval)?;
            checkpoints.push(cp);
            if !checkpoint_approved {
                return Ok((
                    LiveTeamViewSnapshot {
                        team_id: def.team_id.clone(),
                        team_name: def.name.clone(),
                        pattern: def.pattern.clone(),
                        isolation_mode: isolation,
                        overall_status: "awaiting_review".to_string(),
                        total_tokens: 0,
                        total_cost_usd,
                        budget_cap: def.budget_cap.clone(),
                        budget_display_label: format_budget_label(
                            0,
                            total_cost_usd,
                            &def.budget_cap,
                        ),
                        substitutions: resolved.substitutions.clone(),
                        agents: Vec::new(),
                        messages: vec!["Paused at human checkpoint before agent execution.".into()],
                        checkpoints,
                        merge_tickets,
                    },
                    active_lanes,
                ));
            }
        }

        // Prepare isolated lanes upfront for Git repos (`NFR-014-01`).
        let mut lane_map: BTreeMap<String, GitWorktreeLane> = BTreeMap::new();
        if matches!(isolation, WorkspaceIsolationMode::IsolatedGitWorktrees) {
            for unit in &work_units {
                let lane_id = format!("{}-{}", def.team_id, unit.agent_id);
                let lane =
                    GitWorktreeManager::acquire_lane(workspace_root, worktree_base, &lane_id)?;
                lane_map.insert(unit.agent_id.clone(), lane);
            }
        }

        // Execute units respecting budget cap & crash isolation (`NFR-014-02`, `NFR-014-03`).
        let is_parallel = matches!(def.pattern, OrchestrationPattern::Parallel)
            && matches!(isolation, WorkspaceIsolationMode::IsolatedGitWorktrees);

        if is_parallel {
            let mut handles = Vec::new();
            for unit in work_units {
                let target_dir = lane_map
                    .get(&unit.agent_id)
                    .map_or_else(|| workspace_root.to_path_buf(), |l| l.worktree_path.clone());
                let lane_opt = lane_map.get(&unit.agent_id).cloned();
                let handle = tokio::spawn(async move {
                    if unit.simulate_crash {
                        panic!("simulated crash in isolated agent '{}'", unit.agent_id);
                    }
                    let res = apply_work_unit(&target_dir, &unit, lane_opt.is_some());
                    (unit, target_dir, lane_opt, res)
                });
                handles.push(handle);
            }

            for handle in handles {
                match handle.await {
                    Ok((unit, target_dir, lane_opt, Ok(()))) => {
                        total_tokens = total_tokens.saturating_add(unit.tokens_used);
                        if let (Some(acc), Some(c)) = (total_cost_usd.as_mut(), unit.cost_usd) {
                            *acc += c;
                        } else if unit.cost_usd.is_none() {
                            total_cost_usd = None;
                        }
                        if exceeds_budget(total_tokens, total_cost_usd, &def.budget_cap) {
                            budget_exhausted = true;
                        }
                        let _ = AgentTeamCoordinator::send_mailbox(
                            store,
                            team_rec.team_run_id,
                            unit.role,
                            AgentRole::SpecAuditor,
                            MailboxMessageKind::Handoff,
                            &format!("{} finished", unit.agent_id),
                            json!({"summary": unit.summary_message}).to_string(),
                            vec![],
                        );
                        messages.push(format!("[{}] {}", unit.agent_id, unit.summary_message));
                        agent_statuses.push(AgentExecutionStatus {
                            agent_id: unit.agent_id.clone(),
                            role: unit.role,
                            state: if budget_exhausted {
                                "stopped_budget".to_string()
                            } else {
                                "completed".to_string()
                            },
                            worktree_path: Some(target_dir),
                            tokens_used: unit.tokens_used,
                            cost_usd: unit.cost_usd,
                            error: None,
                        });
                        if let Some(lane) = lane_opt {
                            merge_tickets.push(MergeReviewTicket {
                                ticket_id: format!("merge-{}", lane.lane_id),
                                agent_id: unit.agent_id.clone(),
                                branch_name: lane.branch_name.clone(),
                                worktree_path: lane.worktree_path.clone(),
                                changed_files: vec![unit.relative_file.clone()],
                                commit_message: unit.commit_message.clone(),
                                status: "pending_review".to_string(),
                            });
                            active_lanes.push(lane);
                        }
                    }
                    Ok((unit, target_dir, _, Err(err))) => {
                        agent_statuses.push(AgentExecutionStatus {
                            agent_id: unit.agent_id.clone(),
                            role: unit.role,
                            state: "failed_isolated".to_string(),
                            worktree_path: Some(target_dir),
                            tokens_used: unit.tokens_used,
                            cost_usd: unit.cost_usd,
                            error: Some(err.to_string()),
                        });
                    }
                    Err(join_err) => {
                        // Crash isolation (`NFR-014-03`): panic inside spawned task never crashes app.
                        messages.push(format!(
                            "[crash-isolated] Agent task panicked safely without affecting host app: {join_err}"
                        ));
                        agent_statuses.push(AgentExecutionStatus {
                            agent_id: "crashed-agent".to_string(),
                            role: AgentRole::Implementer,
                            state: "failed_isolated".to_string(),
                            worktree_path: None,
                            tokens_used: 0,
                            cost_usd: None,
                            error: Some(format!("isolated panic: {join_err}")),
                        });
                    }
                }
            }
        } else {
            // Sequential, Supervisor, or serialized non-git fallback (`REQ-014-01`, `REQ-014-02` §8).
            for unit in work_units {
                if exceeds_budget(total_tokens, total_cost_usd, &def.budget_cap) {
                    budget_exhausted = true;
                    agent_statuses.push(AgentExecutionStatus {
                        agent_id: unit.agent_id.clone(),
                        role: unit.role,
                        state: "stopped_budget".to_string(),
                        worktree_path: None,
                        tokens_used: 0,
                        cost_usd: None,
                        error: Some("Stopped before launch: team budget cap reached.".into()),
                    });
                    continue;
                }

                let target_dir = lane_map
                    .get(&unit.agent_id)
                    .map_or_else(|| workspace_root.to_path_buf(), |l| l.worktree_path.clone());
                let lane_opt = lane_map.get(&unit.agent_id).cloned();
                let target_c = target_dir.clone();
                let is_git = lane_opt.is_some();
                let unit_id = unit.agent_id.clone();
                let unit_role = unit.role;
                let unit_tokens = unit.tokens_used;
                let unit_cost = unit.cost_usd;
                let unit_summary = unit.summary_message.clone();
                let unit_file = unit.relative_file.clone();
                let unit_commit = unit.commit_message.clone();

                let handle = tokio::spawn(async move {
                    if unit.simulate_crash {
                        panic!("simulated crash in isolated agent '{}'", unit.agent_id);
                    }
                    apply_work_unit(&target_c, &unit, is_git)
                });

                match handle.await {
                    Ok(Ok(())) => {
                        total_tokens = total_tokens.saturating_add(unit_tokens);
                        if let (Some(acc), Some(c)) = (total_cost_usd.as_mut(), unit_cost) {
                            *acc += c;
                        } else if unit_cost.is_none() {
                            total_cost_usd = None;
                        }
                        if exceeds_budget(total_tokens, total_cost_usd, &def.budget_cap) {
                            budget_exhausted = true;
                        }
                        let _ = AgentTeamCoordinator::send_mailbox(
                            store,
                            team_rec.team_run_id,
                            unit_role,
                            AgentRole::SpecAuditor,
                            MailboxMessageKind::Handoff,
                            &format!("{unit_id} finished"),
                            json!({"summary": unit_summary}).to_string(),
                            vec![],
                        );
                        messages.push(format!("[{unit_id}] {unit_summary}"));
                        agent_statuses.push(AgentExecutionStatus {
                            agent_id: unit_id.clone(),
                            role: unit_role,
                            state: "completed".to_string(),
                            worktree_path: Some(target_dir),
                            tokens_used: unit_tokens,
                            cost_usd: unit_cost,
                            error: None,
                        });
                        if let Some(lane) = lane_opt {
                            merge_tickets.push(MergeReviewTicket {
                                ticket_id: format!("merge-{}", lane.lane_id),
                                agent_id: unit_id,
                                branch_name: lane.branch_name.clone(),
                                worktree_path: lane.worktree_path.clone(),
                                changed_files: vec![unit_file],
                                commit_message: unit_commit,
                                status: "pending_review".to_string(),
                            });
                            active_lanes.push(lane);
                        }
                    }
                    Ok(Err(err)) => {
                        agent_statuses.push(AgentExecutionStatus {
                            agent_id: unit_id,
                            role: unit_role,
                            state: "failed_isolated".to_string(),
                            worktree_path: Some(target_dir),
                            tokens_used: unit_tokens,
                            cost_usd: unit_cost,
                            error: Some(err.to_string()),
                        });
                    }
                    Err(join_err) => {
                        messages.push(format!("[{unit_id}] crash isolated cleanly: {join_err}"));
                        agent_statuses.push(AgentExecutionStatus {
                            agent_id: unit_id,
                            role: unit_role,
                            state: "failed_isolated".to_string(),
                            worktree_path: Some(target_dir),
                            tokens_used: 0,
                            cost_usd: None,
                            error: Some(format!("isolated panic: {join_err}")),
                        });
                    }
                }
            }
        }

        let overall_status = if budget_exhausted {
            "budget_exhausted".to_string()
        } else if !merge_tickets.is_empty() {
            "awaiting_review".to_string()
        } else {
            "completed".to_string()
        };

        let snapshot = LiveTeamViewSnapshot {
            team_id: def.team_id.clone(),
            team_name: def.name.clone(),
            pattern: def.pattern.clone(),
            isolation_mode: isolation,
            overall_status,
            total_tokens,
            total_cost_usd,
            budget_cap: def.budget_cap.clone(),
            budget_display_label: format_budget_label(
                total_tokens,
                total_cost_usd,
                &def.budget_cap,
            ),
            substitutions: resolved.substitutions.clone(),
            agents: agent_statuses,
            messages,
            checkpoints,
            merge_tickets,
        };
        Ok((snapshot, active_lanes))
    }

    /// Reviews and merges an isolated agent worktree branch into `repo_root` ONLY after explicit
    /// human review approval (`AC-014-02`, `AC-014-04`, `NFR-014-04`).
    pub fn review_and_merge_lane(
        store: &AxionStore,
        session_id: IdBytes,
        repo_root: &Path,
        lane: &GitWorktreeLane,
        ticket: &mut MergeReviewTicket,
        reviewer_approved: bool,
    ) -> Result<MergeDecisionOutcome, ServiceError> {
        if !reviewer_approved {
            ticket.status = "rejected".to_string();
            let _ = GitWorktreeManager::cleanup_lane(repo_root, lane);
            let _ = store.append_audit_log(
                Some(session_id),
                "team-merge-review",
                &ticket.branch_name,
                PermissionTier::WorkspaceWrite,
                "rejected",
                &json!({"ticket_id": ticket.ticket_id}).to_string(),
            );
            return Ok(MergeDecisionOutcome::Rejected {
                branch_name: lane.branch_name.clone(),
            });
        }

        match GitWorktreeManager::verify_and_merge_lane(
            repo_root,
            lane,
            None,
            &ticket.commit_message,
        ) {
            Ok(merged_sha) => {
                ticket.status = "merged".to_string();
                let _ = store.append_audit_log(
                    Some(session_id),
                    "team-merge-review",
                    &ticket.branch_name,
                    PermissionTier::WorkspaceWrite,
                    "merged",
                    &json!({"ticket_id": ticket.ticket_id, "merged_sha": merged_sha}).to_string(),
                );
                Ok(MergeDecisionOutcome::Merged { merged_sha })
            }
            Err(ServiceError::WorktreeConflict(reason)) => {
                // Surface conflicts explicitly without silent auto-resolution (`NFR-014-04`).
                ticket.status = "conflict_surfaced".to_string();
                let _ = store.append_audit_log(
                    Some(session_id),
                    "team-merge-review",
                    &ticket.branch_name,
                    PermissionTier::WorkspaceWrite,
                    "conflict_surfaced",
                    &json!({"ticket_id": ticket.ticket_id, "reason": reason}).to_string(),
                );
                Ok(MergeDecisionOutcome::ConflictSurfaced {
                    branch_name: lane.branch_name.clone(),
                    reason,
                })
            }
            Err(other) => Err(other),
        }
    }
}

fn apply_work_unit(
    target_dir: &Path,
    unit: &AgentWorkUnit,
    stage_and_commit: bool,
) -> Result<(), ServiceError> {
    let target_file = target_dir.join(&unit.relative_file);
    if let Some(parent) = target_file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))?;
    }
    std::fs::write(&target_file, &unit.file_contents)
        .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))?;

    if stage_and_commit {
        let add = std::process::Command::new("git")
            .args(["add", "-A"])
            .current_dir(target_dir)
            .output()
            .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))?;
        if !add.status.success() {
            return Err(ServiceError::WorktreeConflict(
                String::from_utf8_lossy(&add.stderr).trim().to_string(),
            ));
        }
        let commit = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=AXION Team Agent",
                "-c",
                "user.email=team@axion.local",
                "commit",
                "-m",
                &unit.commit_message,
            ])
            .current_dir(target_dir)
            .output()
            .map_err(|err| ServiceError::WorktreeConflict(err.to_string()))?;
        if !commit.status.success() {
            return Err(ServiceError::WorktreeConflict(
                String::from_utf8_lossy(&commit.stderr).trim().to_string(),
            ));
        }
    }
    Ok(())
}

fn exceeds_budget(total_tokens: u64, total_cost_usd: Option<f64>, cap: &TeamBudgetCap) -> bool {
    if total_tokens > cap.max_tokens {
        return true;
    }
    if let (Some(cost), Some(max_usd)) = (total_cost_usd, cap.max_usd)
        && cost > max_usd
    {
        return true;
    }
    false
}

fn format_budget_label(
    total_tokens: u64,
    total_cost_usd: Option<f64>,
    cap: &TeamBudgetCap,
) -> String {
    match (total_cost_usd, cap.max_usd) {
        (Some(cost), Some(max_usd)) => {
            format!("${cost:.2} / ${max_usd:.2} cap · {total_tokens} tok")
        }
        _ => format!("{total_tokens} / {} tok (conservative cap)", cap.max_tokens),
    }
}
