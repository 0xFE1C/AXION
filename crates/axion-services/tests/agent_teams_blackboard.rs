//! Integration tests for `T014`: Peer-to-Peer Agent Teams, Shared Blackboard,
//! Typed Mailbox, and bounded Adversarial Critic escalation (`INV-007`).

use axion_services::teams::{
    AdversarialCritic, AgentTeamCoordinator, CritiqueVerdict, role_mailbox_key,
};
use axion_storage::schema::{
    AgentRole, BlackboardArtifactRecord, DagNodeStatus, MailboxMessageKind,
};
use axion_storage::{AxionStore, next_ulid_bytes};
use tempfile::tempdir;

struct NoTodoSpecAuditor;

impl AdversarialCritic for NoTodoSpecAuditor {
    fn role(&self) -> AgentRole {
        AgentRole::SpecAuditor
    }

    fn critique(&self, artifact: &BlackboardArtifactRecord) -> CritiqueVerdict {
        if artifact.content_utf8.contains("todo!()") {
            CritiqueVerdict::Reject {
                defects: vec!["Placeholder todo!() violates zero-placeholder law".to_string()],
            }
        } else {
            CritiqueVerdict::Pass {
                summary: "Zero placeholders; matches contract.".to_string(),
            }
        }
    }
}

#[test]
fn agent_teams_blackboard_critique_passes_after_revision_and_escalates_when_exhausted()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("teams.redb"))?;
    let session_id = next_ulid_bytes();
    let dag_run_id = next_ulid_bytes();
    let auditor = NoTodoSpecAuditor;

    // 1. Happy path: v1 rejected -> Implementer publishes v2 -> SpecAuditor sends VerificationPass.
    let mut team = AgentTeamCoordinator::start_team_run(
        &store,
        session_id,
        dag_run_id,
        vec![AgentRole::Implementer, AgentRole::SpecAuditor],
        3,
    )?;

    let v1 = AgentTeamCoordinator::publish_artifact(
        &store,
        team.team_run_id,
        AgentRole::Implementer,
        "patch/auth.rs",
        "text/x-rust",
        "fn auth() { todo!() }".to_string(),
    )?;
    assert_eq!(v1.version, 1);

    let r1 = AgentTeamCoordinator::run_critique_round(&store, &mut team, &v1, &auditor)?;
    assert!(matches!(r1, CritiqueVerdict::Reject { .. }));
    assert_eq!(team.critique_round, 1);

    let v2 = AgentTeamCoordinator::publish_artifact(
        &store,
        team.team_run_id,
        AgentRole::Implementer,
        "patch/auth.rs",
        "text/x-rust",
        "fn auth() -> bool { true }".to_string(),
    )?;
    assert_eq!(v2.version, 2);

    let r2 = AgentTeamCoordinator::run_critique_round(&store, &mut team, &v2, &auditor)?;
    assert!(matches!(r2, CritiqueVerdict::Pass { .. }));
    assert_eq!(team.status, DagNodeStatus::Completed);

    let inbox =
        store.list_mailbox_messages(team.team_run_id, role_mailbox_key(AgentRole::Implementer))?;
    assert_eq!(inbox.len(), 2);
    assert_eq!(inbox[0].kind, MailboxMessageKind::VerificationReject);
    assert_eq!(inbox[1].kind, MailboxMessageKind::VerificationPass);

    // 2. Exhaustion path (INV-007): 2 consecutive rejects with max_critique_rounds = 2
    //    halts with AXION_ERR_CRITIQUE_EXHAUSTED and enqueues HITL ApprovalRecord.
    let mut team2 = AgentTeamCoordinator::start_team_run(
        &store,
        session_id,
        dag_run_id,
        vec![AgentRole::Implementer, AgentRole::SpecAuditor],
        2,
    )?;
    let bad1 = AgentTeamCoordinator::publish_artifact(
        &store,
        team2.team_run_id,
        AgentRole::Implementer,
        "patch/broken.rs",
        "text/x-rust",
        "fn x() { todo!() }".to_string(),
    )?;
    let _ = AgentTeamCoordinator::run_critique_round(&store, &mut team2, &bad1, &auditor)?;

    let bad2 = AgentTeamCoordinator::publish_artifact(
        &store,
        team2.team_run_id,
        AgentRole::Implementer,
        "patch/broken.rs",
        "text/x-rust",
        "fn x() { todo!() } // still broken".to_string(),
    )?;
    let err = AgentTeamCoordinator::run_critique_round(&store, &mut team2, &bad2, &auditor)
        .err()
        .ok_or("expected critique exhaustion")?;
    assert_eq!(err.code(), "AXION_ERR_CRITIQUE_EXHAUSTED");
    assert_eq!(team2.status, DagNodeStatus::AwaitingApproval);

    let approvals = store.list_approvals()?;
    assert_eq!(approvals.len(), 1);
    assert!(approvals[0].title.contains("Critique exhausted"));
    Ok(())
}
