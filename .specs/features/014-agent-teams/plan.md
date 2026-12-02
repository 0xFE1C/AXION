# Plan - Feature 014 - Agent teams

Status: **Authoritative (M8 — approved at G5 M7, 2026-12-02)** · Milestone: M8
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md)

## 1. Summary and approach

`axion-services::team_orchestrator` builds on `AgentTeamCoordinator` (`teams.rs`) and `GitWorktreeManager` (`worktree.rs`) to deliver validated multi-agent team definitions (role, goal, tools, model), three orchestration patterns (`Sequential`, `Parallel`, `Supervisor`), isolated per-agent git worktrees with mandatory human merge review and explicit conflict surfacing, human checkpoints, per-team USD/token budget caps, crash isolation, and live Mission Control snapshots.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Supports 3+ specialist agents shipping a feature with visible status, cost, messages, checkpoints, and human-reviewed merges. |
| II Architecture | PASS | Each agent owns an isolated worktree & isolated context (`NFR-014-01`); zero shared mutable file state between parallel agents. |
| III Security | PASS | No silent merges; all merge proposals and human checkpoints persist in `TABLE_APPROVAL_QUEUE` and `TABLE_AUDIT_LOG`. |
| IV Connectivity | PASS | Model/tool unavailability substitutes explicit fallbacks surfaced in the team view (`REQ-014-01` §8). |
| V Quality | PASS | `TST-014-01`..`04` verify team validation, parallel isolated worktrees + merge review + conflict surfacing, live status/cost/budget cap/crash isolation, and a 3-agent end-to-end feature shipment with Mission Control UI render. |
| VI Supply chain | PASS | Zero new third-party crates. |
| VII UX | PASS | Live team view populates `MissionControlView` (`Needs your action`, `Running`, `Delivery history`) with clear status, cost/cap, messages, and checkpoint review controls. |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> evidence ledger (`TASK-014-01`..`05`). |

## 3. Architecture and components

- `crates/axion-services/src/team_orchestrator.rs`:
  - `OrchestrationPattern` (`Sequential`, `Parallel`, `Supervisor { supervisor_id }`), `TeamAgentSpec`, `TeamDefinition`, `TeamBudgetCap`, `TeamSubstitution`, `validate_and_resolve_team`.
  - `MergeReviewTicket`, `MergeDecisionOutcome` (`Merged`, `ConflictSurfaced`, `Rejected`), `TeamWorktreeCoordinator` (uses `GitWorktreeManager` for git repos; falls back to serialized writes with explicit warning on non-git workspaces `REQ-014-02` §8).
  - `TeamCheckpoint`, `TeamMessageEntry`, `TeamRunSnapshot`, `TeamOrchestrator` (executes sequential/parallel/supervisor agents in isolated `tokio::spawn` tasks for crash isolation `NFR-014-03`, enforces USD or conservative token budget caps `NFR-014-02` / `REQ-014-03` §8, honors human checkpoints, and gates every merge behind explicit review approval `AC-014-02`, `AC-014-04`).

## 4. Data model and storage

- Uses existing `TABLE_TEAM_RUNS`, `TABLE_BLACKBOARD`, `TABLE_AGENT_MAILBOX`, `TABLE_APPROVAL_QUEUE`, and `TABLE_AUDIT_LOG` in `AxionStore`.

## 5. Contracts

- **Zero Silent Merge:** `TeamOrchestrator::stage_agent_work` commits only to the agent's isolated `axion/lane/*` branch and emits a `PendingReview` `MergeReviewTicket`; `approve_and_merge_ticket` requires explicit `reviewer_approved: true`.
- **Conflict Honesty:** `GitWorktreeManager` aborts conflicting merges and `approve_and_merge_ticket` returns `MergeDecisionOutcome::ConflictSurfaced` with exact files (`NFR-014-04`).

## 6. Key decisions (ADR links)

- [ADR-0002 crate layout](../../decisions/ADR-0002-crate-layout.md)
- [ADR-0004 event-sourced sessions](../../decisions/ADR-0004-event-sourced-sessions.md)
- [ADR-0009 sandbox per OS](../../decisions/ADR-0009-sandbox-per-os.md)

## 7. Test strategy

- `TST-014-01` (`AC-014-01`): `crates/axion-services/tests/workflows_m8_acceptance.rs` — team definition validation for sequential/parallel/supervisor patterns + unavailable model/tool substitution notice (`REQ-014-01` §8).
- `TST-014-02` (`AC-014-02`): Real temp Git repo with parallel agents in separate `git worktree` directories, verifying zero merge before review, merge conflict surfacing without silent auto-resolution (`NFR-014-04`), worktree cleanup, and non-git serialized fallback warning (`REQ-014-02` §8).
- `TST-014-03` (`AC-014-03`): Live team snapshot status, cost/token accounting (`REQ-014-03` §8 conservative token fallback), mailbox messages, budget cap stopping team (`NFR-014-02`), and crashing agent panic isolation (`NFR-014-03`).
- `TST-014-04` (`AC-014-04`): `crates/axion-app/tests/workflows_m8_e2e_ui.rs` — 3-agent team (`Planner`, `Coder`, `Reviewer`) ships a feature across isolated git worktrees, honors human checkpoint + merge review, plus renders live `MissionControlView` inside `AppWindow` (`m8-mission-control-workflows.png`).

## 8. Fallback implementations and degradation behavior

- `REQ-014-01` §8: Unavailable model/tool substitutes declared fallback and surfaces substitution banner in team view.
- `REQ-014-02` §8: Non-git workspace serializes writes safely and emits a clear warning.
- `REQ-014-03` §8: Missing USD pricing displays token counts and enforces a conservative token cap.

## 9. Security and threat notes

- Inter-agent mailbox messages and worktree diffs are untrusted until reviewed; merges never bypass human approval.

## 10. Rollout, migration, rollback

- Uses existing `schema v1` tables; ephemeral worktrees clean up cleanly on merge, rejection, or cancellation.

## 11. Risks and mitigations

- **Orphaned git worktrees after crash:** `cleanup_lane` removes worktree directories and ephemeral `axion/lane/*` branches deterministically.

## 12. Research references

- [R01 Agent harness design](../../research/findings/R01-agent-harness-design.md) · [R13 Agent product UX](../../research/findings/R13-agent-product-ux.md).
