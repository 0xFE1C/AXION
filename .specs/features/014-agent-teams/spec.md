# Feature 014 - Agent teams

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M8 · Depends on: 006, 008 · Personas: P1, P2, P4
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Teams let a planner, coder, tester, and reviewer work in parallel with isolated worktrees, visible status and cost, and human checkpoints.

## 2. Goals and non-goals

### Goals

- Define agents with role, goal, tools, and model.
- Sequential, parallel, and supervisor orchestration.
- Isolated git worktrees with reviewed merges.
- Live team view with status, cost, messages, checkpoints, budget caps.

### Non-goals

- Pooling subscriptions.
- Unlimited autonomous organizations.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: define agents with role, goal, tools, and model.
- As a knowledge worker (P2), I want the following outcome: sequential, parallel, and supervisor orchestration.
- As a automator or power user (P4), I want the following outcome: isolated git worktrees with reviewed merges.
- As a solo full-stack or mobile developer (P1), I want the following outcome: live team view with status, cost, messages, checkpoints, budget caps.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-014-01 | The user shall define agents with a role, goal, tools, and model and choose an orchestration pattern (sequential, parallel, supervisor). | MUST | seed §4.4 |
| REQ-014-02 | Each agent shall work in an isolated git worktree; merges require review. | MUST | seed §4.4 |
| REQ-014-03 | A live team view shall show status, cost, messages, and human checkpoints, with per-team budget caps. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-014-01 | Given a team definition, when saved, then each agent has role/goal/tools/model and the selected pattern is validated. | REQ-014-01 | team orchestration demo |
| AC-014-02 | Given parallel agents, when they work, then each uses an isolated worktree and no merge occurs without review. | REQ-014-02 | team orchestration demo |
| AC-014-03 | Given a running team, when viewing, then status, cost, messages, checkpoints, and the budget cap are visible and enforced. | REQ-014-03 | team orchestration demo |
| AC-014-04 | Given a three-agent team, when it ships a feature, then checkpoints are honored and the merge is reviewed. | REQ-014-02, REQ-014-03 | three-agent demo |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-014-01 | No shared mutable state between agents. | Measured per test strategy and the feature plan |
| NFR-014-02 | Budget enforcement stops the team. | Measured per test strategy and the feature plan |
| NFR-014-03 | A crashing agent cannot crash the app. | Measured per test strategy and the feature plan |
| NFR-014-04 | Merge conflicts are surfaced, not auto-resolved silently. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Merge conflict.
- Agent failure.
- Budget exhaustion.
- Worktree cleanup.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-014-01 | If a model or tool is unavailable, substitute a fallback and show the substitution in the team view. |
| REQ-014-02 | If worktrees are unavailable (non-git workspace), serialize writes and warn. |
| REQ-014-03 | If cost accounting is unavailable, show token counts and apply a conservative cap. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Subscription pooling.
- Autonomous organizations.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Default orchestration patterns.]
- [NEEDS CLARIFICATION: Merge policy and review UX.]

---
Traceability: REQ-014-01, REQ-014-02, REQ-014-03 -> AC-014-01, AC-014-02, AC-014-03, AC-014-04. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
