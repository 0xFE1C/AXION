//! Peer-to-Peer Agent Teams, Shared Blackboard & Adversarial Critic/Verifier Loops (`T014`).
//!
//! Specialists (*Architect*, *Implementer*, *Spec-Auditor*, *Visual/QA Verifier*,
//! *Office/Data Specialist*, *Researcher*) operate in isolated L1 contexts, exchange
//! versioned artifacts on `TABLE_BLACKBOARD`, communicate via typed `TABLE_AGENT_MAILBOX`
//! envelopes, and enforce bounded critique rounds (`INV-007`).

use crate::ServiceError;
use axion_storage::schema::{
    AgentRole, ApprovalRecord, ApprovalStatus, BlackboardArtifactRecord, DagNodeStatus, IdBytes,
    MailboxMessageKind, MailboxMessageRecord, PermissionTier, TeamRunRecord,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};

/// Canonical string routing key for a specialist role in `TABLE_AGENT_MAILBOX`.
#[must_use]
pub const fn role_mailbox_key(role: AgentRole) -> &'static str {
    match role {
        AgentRole::Architect => "architect",
        AgentRole::Implementer => "implementer",
        AgentRole::SpecAuditor => "spec_auditor",
        AgentRole::VisualQaVerifier => "qa_verifier",
        AgentRole::OfficeDataSpecialist => "office_specialist",
        AgentRole::Researcher => "researcher",
    }
}

/// Verdict returned by an adversarial specialist critic evaluating a blackboard artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CritiqueVerdict {
    Pass { summary: String },
    Reject { defects: Vec<String> },
}

/// Evaluates a versioned [`BlackboardArtifactRecord`] inside an isolated L1 context.
pub trait AdversarialCritic: Send + Sync {
    /// Returns [`AgentRole`] identity of this critic (e.g. `SpecAuditor` or `VisualQaVerifier`).
    fn role(&self) -> AgentRole;

    /// Evaluates `artifact` in isolation and returns `Pass` or `Reject`.
    fn critique(&self, artifact: &BlackboardArtifactRecord) -> CritiqueVerdict;
}

/// Peer-to-Peer Agent Team coordinator persisted in `redb`.
pub struct AgentTeamCoordinator;

impl AgentTeamCoordinator {
    /// Starts a new P2P Agent Team run with bounded `max_critique_rounds` (`INV-007`).
    pub fn start_team_run(
        store: &AxionStore,
        session_id: IdBytes,
        dag_run_id: IdBytes,
        active_roles: Vec<AgentRole>,
        max_critique_rounds: u32,
    ) -> Result<TeamRunRecord, ServiceError> {
        let now = now_ms();
        let run = TeamRunRecord {
            team_run_id: next_ulid_bytes(),
            session_id,
            dag_run_id,
            active_roles,
            critique_round: 0,
            max_critique_rounds: max_critique_rounds.max(1),
            status: DagNodeStatus::Running,
            created_at_ms: now,
            updated_at_ms: now,
        };
        store.upsert_team_run(&run)?;
        Ok(run)
    }

    /// Publishes the next monotonically versioned artifact under `(team_run_id, artifact_key)`.
    pub fn publish_artifact(
        store: &AxionStore,
        team_run_id: IdBytes,
        author_role: AgentRole,
        artifact_key: &str,
        mime_type: &str,
        content_utf8: String,
    ) -> Result<BlackboardArtifactRecord, ServiceError> {
        let existing = store.list_blackboard_artifacts(team_run_id)?;
        let next_ver = existing
            .iter()
            .filter(|a| a.artifact_key == artifact_key)
            .map(|a| a.version)
            .max()
            .unwrap_or(0)
            .saturating_add(1);

        let hash = *blake3::hash(content_utf8.as_bytes()).as_bytes();
        let rec = BlackboardArtifactRecord {
            team_run_id,
            artifact_key: artifact_key.to_string(),
            version: next_ver,
            author_role,
            mime_type: mime_type.to_string(),
            content_utf8,
            content_hash: hash,
            created_at_ms: now_ms(),
        };
        store.put_blackboard_artifact(&rec)?;
        Ok(rec)
    }

    /// Sends a typed peer-to-peer message via `TABLE_AGENT_MAILBOX`.
    #[allow(clippy::too_many_arguments)]
    pub fn send_mailbox(
        store: &AxionStore,
        team_run_id: IdBytes,
        sender_role: AgentRole,
        recipient_role: AgentRole,
        kind: MailboxMessageKind,
        subject: &str,
        body_json: String,
        blackboard_refs: Vec<(String, u64)>,
    ) -> Result<MailboxMessageRecord, ServiceError> {
        let recipient_key = role_mailbox_key(recipient_role);
        let next_seq = store
            .list_mailbox_messages(team_run_id, recipient_key)?
            .last()
            .map_or(1, |m| m.msg_seq.saturating_add(1));

        let msg = MailboxMessageRecord {
            team_run_id,
            msg_seq: next_seq,
            sender_role,
            recipient_role,
            kind,
            subject: subject.to_string(),
            body_json,
            blackboard_refs,
            acknowledged: false,
            created_at_ms: now_ms(),
        };
        store.append_mailbox_message(recipient_key, &msg)?;
        Ok(msg)
    }

    /// Runs one adversarial critique round: critic inspects `artifact` in isolation and sends
    /// `VerificationPass` or `VerificationReject` back to the artifact author.
    ///
    /// If `team.critique_round >= team.max_critique_rounds` on rejection (`INV-007`), halts
    /// safely, persists an HITL [`ApprovalRecord`] in `TABLE_APPROVAL_QUEUE`, and returns
    /// [`ServiceError::CritiqueExhausted`] (`AXION_ERR_CRITIQUE_EXHAUSTED`).
    pub fn run_critique_round(
        store: &AxionStore,
        team: &mut TeamRunRecord,
        artifact: &BlackboardArtifactRecord,
        critic: &dyn AdversarialCritic,
    ) -> Result<CritiqueVerdict, ServiceError> {
        let verdict = critic.critique(artifact);
        let bb_ref = vec![(artifact.artifact_key.clone(), artifact.version)];

        match &verdict {
            CritiqueVerdict::Pass { summary } => {
                Self::send_mailbox(
                    store,
                    team.team_run_id,
                    critic.role(),
                    artifact.author_role,
                    MailboxMessageKind::VerificationPass,
                    &format!("PASS: {} v{}", artifact.artifact_key, artifact.version),
                    serde_json::json!({ "summary": summary }).to_string(),
                    bb_ref,
                )?;
                team.status = DagNodeStatus::Completed;
                team.updated_at_ms = now_ms();
                store.upsert_team_run(team)?;
                Ok(verdict)
            }
            CritiqueVerdict::Reject { defects } => {
                team.critique_round = team.critique_round.saturating_add(1);
                team.updated_at_ms = now_ms();

                Self::send_mailbox(
                    store,
                    team.team_run_id,
                    critic.role(),
                    artifact.author_role,
                    MailboxMessageKind::VerificationReject,
                    &format!(
                        "REJECT (round {}/{}): {} v{}",
                        team.critique_round,
                        team.max_critique_rounds,
                        artifact.artifact_key,
                        artifact.version
                    ),
                    serde_json::json!({ "defects": defects }).to_string(),
                    bb_ref,
                )?;

                if team.critique_round >= team.max_critique_rounds {
                    team.status = DagNodeStatus::AwaitingApproval;
                    store.upsert_team_run(team)?;

                    let approval = ApprovalRecord {
                        approval_id: next_ulid_bytes(),
                        session_id: team.session_id,
                        dag_run_id: Some(team.dag_run_id),
                        dag_node_id: Some(artifact.artifact_key.clone()),
                        title: format!(
                            "Critique exhausted on {} ({} rounds)",
                            artifact.artifact_key, team.critique_round
                        ),
                        risk_summary: format!("Unresolved defects: {}", defects.join("; ")),
                        requested_action_json: serde_json::json!({
                            "error_code": "AXION_ERR_CRITIQUE_EXHAUSTED",
                            "artifact_key": artifact.artifact_key,
                            "version": artifact.version,
                            "defects": defects
                        })
                        .to_string(),
                        required_tier: PermissionTier::WorkspaceWrite,
                        status: ApprovalStatus::Pending,
                        created_at_ms: now_ms(),
                        resolved_at_ms: None,
                    };
                    store.upsert_approval(&approval)?;
                    store.append_audit_log(
                        Some(team.session_id),
                        role_mailbox_key(critic.role()),
                        "critique_exhausted",
                        PermissionTier::WorkspaceWrite,
                        "escalated_hitl",
                        &approval.requested_action_json,
                    )?;
                    return Err(ServiceError::CritiqueExhausted(format!(
                        "{} rejected for {} rounds: {}",
                        artifact.artifact_key,
                        team.critique_round,
                        defects.join("; ")
                    )));
                }

                store.upsert_team_run(team)?;
                Ok(verdict)
            }
        }
    }
}
