//! Durable Execution DAG Runner & `redb::Savepoint` Crash Recovery (`T012`).
//!
//! Enforces:
//! - Acyclic DAG validation before persistence (`INV-006`, `AXION_ERR_DAG_CYCLE`)
//! - Core-side `PermissionTier` gate (`INV-010`)
//! - Pre-mutation `redb::Savepoint` (`INV-004`)
//! - Deterministic post-crash recovery of interrupted `Running` nodes.

use crate::ServiceError;
use crate::permissions::{ActionCategory, PermissionDecision, evaluate_permission};
use axion_storage::schema::{
    AgentRole, ApprovalRecord, ApprovalStatus, DagNodeRecord, DagNodeStatus, DagRunRecord, IdBytes,
    PermissionTier, SavepointBoundary, SavepointContract, SavepointRecord,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use std::collections::{HashMap, HashSet, VecDeque};

/// Input specification for a single DAG node.
#[derive(Debug, Clone)]
pub struct DagNodeSpec {
    pub node_id: String,
    pub title: String,
    pub assigned_role: AgentRole,
    pub depends_on: Vec<String>,
    pub verify_cmd: Option<String>,
    pub max_attempts: u32,
}

/// Complete task plan submitted to [`DurableDagRunner::create_run`].
#[derive(Debug, Clone)]
pub struct DagPlanSpec {
    pub goal: String,
    pub nodes: Vec<DagNodeSpec>,
}

/// Outcome of preparing a DAG node for execution.
#[derive(Debug)]
pub enum PrepareNodeOutcome {
    /// Allowed: pre-mutation `Savepoint` captured and node transitioned to `Running`.
    Running {
        node: DagNodeRecord,
        savepoint: SavepointRecord,
    },
    /// Action exceeded active `PermissionTier`; node paused in `AwaitingApproval`.
    AwaitingApproval {
        node: DagNodeRecord,
        approval: ApprovalRecord,
    },
}

/// Validates that `plan` is strictly acyclic using Kahn's topological sort (`INV-006`).
pub fn validate_acyclic(plan: &DagPlanSpec) -> Result<Vec<String>, ServiceError> {
    let mut in_degree: HashMap<&str, usize> = HashMap::new();
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();

    for node in &plan.nodes {
        if in_degree.insert(node.node_id.as_str(), 0).is_some() {
            return Err(ServiceError::DagCycle(format!(
                "duplicate node_id '{}'",
                node.node_id
            )));
        }
        children.entry(node.node_id.as_str()).or_default();
    }

    for node in &plan.nodes {
        for dep in &node.depends_on {
            if !in_degree.contains_key(dep.as_str()) {
                return Err(ServiceError::DagCycle(format!(
                    "node '{}' depends on unknown node '{dep}'",
                    node.node_id
                )));
            }
            if dep == &node.node_id {
                return Err(ServiceError::DagCycle(format!(
                    "self-cycle on node '{}'",
                    node.node_id
                )));
            }
            children
                .entry(dep.as_str())
                .or_default()
                .push(node.node_id.as_str());
            if let Some(d) = in_degree.get_mut(node.node_id.as_str()) {
                *d += 1;
            }
        }
    }

    let mut queue: VecDeque<&str> = in_degree
        .iter()
        .filter_map(|(&id, &deg)| (deg == 0).then_some(id))
        .collect();
    let mut order = Vec::with_capacity(plan.nodes.len());

    while let Some(curr) = queue.pop_front() {
        order.push(curr.to_string());
        if let Some(nexts) = children.get(curr) {
            for &nxt in nexts {
                if let Some(d) = in_degree.get_mut(nxt) {
                    *d -= 1;
                    if *d == 0 {
                        queue.push_back(nxt);
                    }
                }
            }
        }
    }

    if order.len() != plan.nodes.len() {
        return Err(ServiceError::DagCycle(
            "dependency cycle detected in DAG plan".to_string(),
        ));
    }

    Ok(order)
}

/// Durable execution coordinator persisted in `redb`.
pub struct DurableDagRunner;

impl DurableDagRunner {
    /// Validates acyclicity (`INV-006`) and persists the full DAG run, nodes, and edges.
    pub fn create_run(
        store: &AxionStore,
        session_id: IdBytes,
        workspace_id: Option<IdBytes>,
        plan: &DagPlanSpec,
    ) -> Result<DagRunRecord, ServiceError> {
        let _topo = validate_acyclic(plan)?;
        let run_id = next_ulid_bytes();
        let now = now_ms();

        let run = DagRunRecord {
            run_id,
            session_id,
            workspace_id,
            goal: plan.goal.clone(),
            status: DagNodeStatus::Ready,
            created_at_ms: now,
            updated_at_ms: now,
        };
        store.upsert_dag_run(&run)?;

        for node in &plan.nodes {
            let status = if node.depends_on.is_empty() {
                DagNodeStatus::Ready
            } else {
                DagNodeStatus::Pending
            };
            store.upsert_dag_node(&DagNodeRecord {
                run_id,
                node_id: node.node_id.clone(),
                title: node.title.clone(),
                assigned_role: node.assigned_role,
                status,
                pre_savepoint_id: None,
                git_worktree_path: None,
                git_lane_branch: None,
                verify_cmd: node.verify_cmd.clone(),
                attempts: 0,
                max_attempts: node.max_attempts.max(1),
                last_error_code: None,
                updated_at_ms: now,
            })?;
            for parent in &node.depends_on {
                store.add_dag_edge(run_id, parent, &node.node_id)?;
            }
        }

        Ok(run)
    }

    /// Enforces `PermissionTier` (`INV-010`), captures a pre-mutation `redb::Savepoint` (`INV-004`),
    /// and transitions `node_id` to `Running` or `AwaitingApproval`.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_node_execution(
        store: &AxionStore,
        session_id: IdBytes,
        run_id: IdBytes,
        node_id: &str,
        tier: PermissionTier,
        action: ActionCategory,
        git_head_sha: Option<String>,
        worktree_path: Option<String>,
        lane_branch: Option<String>,
    ) -> Result<PrepareNodeOutcome, ServiceError> {
        let mut node = store
            .list_dag_nodes(run_id)?
            .into_iter()
            .find(|n| n.node_id == node_id)
            .ok_or_else(|| ServiceError::DagCycle(format!("node '{node_id}' not found")))?;

        match evaluate_permission(tier, action) {
            PermissionDecision::Deny => {
                store.append_audit_log(
                    Some(session_id),
                    "dag-runner",
                    "permission_denied",
                    tier,
                    "deny",
                    &format!("{{\"node_id\":\"{node_id}\",\"action\":\"{action:?}\"}}"),
                )?;
                return Err(ServiceError::PermissionDenied(format!(
                    "action {action:?} denied under tier {tier:?}"
                )));
            }
            PermissionDecision::Prompt => {
                let approval = ApprovalRecord {
                    approval_id: next_ulid_bytes(),
                    session_id,
                    dag_run_id: Some(run_id),
                    dag_node_id: Some(node_id.to_string()),
                    title: format!("Approve {}: {action:?}", node.title),
                    risk_summary: format!("Requested {action:?} exceeds current {tier:?} tier"),
                    requested_action_json: format!(
                        "{{\"node_id\":\"{node_id}\",\"action\":\"{action:?}\"}}"
                    ),
                    required_tier: PermissionTier::ScopedRuntime,
                    status: ApprovalStatus::Pending,
                    created_at_ms: now_ms(),
                    resolved_at_ms: None,
                };
                store.upsert_approval(&approval)?;
                node.status = DagNodeStatus::AwaitingApproval;
                node.updated_at_ms = now_ms();
                store.upsert_dag_node(&node)?;
                return Ok(PrepareNodeOutcome::AwaitingApproval { node, approval });
            }
            PermissionDecision::Allow => {}
        }

        // Capture pre-mutation persistent redb::Savepoint (INV-004).
        let savepoint = store.create_savepoint(
            SavepointBoundary::PreDagNodeMutation,
            run_id,
            node_id,
            git_head_sha,
            &node.title,
        )?;

        node.status = DagNodeStatus::Running;
        node.attempts = node.attempts.saturating_add(1);
        node.pre_savepoint_id = Some(savepoint.savepoint_record_id);
        node.git_worktree_path = worktree_path;
        node.git_lane_branch = lane_branch;
        node.updated_at_ms = now_ms();
        store.upsert_dag_node(&node)?;

        Ok(PrepareNodeOutcome::Running { node, savepoint })
    }

    /// Marks `node_id` as `Completed` and promotes downstream `Pending` children whose
    /// parent dependencies are all `Completed` to `Ready`.
    pub fn complete_node(
        store: &AxionStore,
        run_id: IdBytes,
        node_id: &str,
    ) -> Result<Vec<String>, ServiceError> {
        let mut nodes = store.list_dag_nodes(run_id)?;
        let now = now_ms();
        for n in &mut nodes {
            if n.node_id == node_id {
                n.status = DagNodeStatus::Completed;
                n.updated_at_ms = now;
                store.upsert_dag_node(n)?;
            }
        }

        // Build reverse parent lookup from TABLE_DAG_EDGES via AxionStore.
        let mut parents_of: HashMap<String, Vec<String>> = HashMap::new();
        for (parent, child) in store.list_dag_edges(run_id)? {
            parents_of.entry(child).or_default().push(parent);
        }

        let completed_set: HashSet<String> = nodes
            .iter()
            .filter(|n| n.status == DagNodeStatus::Completed)
            .map(|n| n.node_id.clone())
            .collect();

        let mut promoted = Vec::new();
        for mut n in nodes {
            if n.status == DagNodeStatus::Pending {
                let all_parents_done = parents_of
                    .get(&n.node_id)
                    .is_none_or(|ps| ps.iter().all(|p| completed_set.contains(p)));
                if all_parents_done {
                    n.status = DagNodeStatus::Ready;
                    n.updated_at_ms = now;
                    store.upsert_dag_node(&n)?;
                    promoted.push(n.node_id);
                }
            }
        }

        Ok(promoted)
    }

    /// Scans `run_id` after crash/restart, restores pre-node persistent `Savepoint`s for
    /// any interrupted `Running` nodes, and transitions them to `Ready` or `AwaitingApproval`.
    pub fn recover_interrupted_run(
        store: &AxionStore,
        run_id: IdBytes,
    ) -> Result<Vec<DagNodeRecord>, ServiceError> {
        let interrupted: Vec<DagNodeRecord> = store
            .list_dag_nodes(run_id)?
            .into_iter()
            .filter(|n| n.status == DagNodeStatus::Running)
            .collect();

        let mut recovered = Vec::new();
        for mut node in interrupted {
            if let Some(sp_id) = node.pre_savepoint_id {
                store.restore_savepoint(sp_id)?;
            }
            node.status = if node.attempts >= node.max_attempts {
                DagNodeStatus::AwaitingApproval
            } else {
                DagNodeStatus::Ready
            };
            node.updated_at_ms = now_ms();
            store.upsert_dag_node(&node)?;
            recovered.push(node);
        }

        Ok(recovered)
    }
}
