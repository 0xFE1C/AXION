# Feature 006 - Agent runtime

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M2 · Depends on: 003, 004, 008 · Personas: P1, P2, P4
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

The agent loop streams model output, executes tools, feeds results back, and can be cancelled at any moment. Context, checkpoints, and budgets keep long work recoverable and honest.

## 2. Goals and non-goals

### Goals

- A turn streams and can be cancelled within one second.
- Compaction preserves pinned context and @ mentions.
- Sessions are resumable, forkable, and checkpointed.
- A visible plan and enforced budgets prevent runaway work.
- Recorded sessions replay deterministically.

### Non-goals

- Autonomous background work outside automations.
- A hosted multi-tenant agent service.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: a turn streams and can be cancelled within one second.
- As a knowledge worker (P2), I want the following outcome: compaction preserves pinned context and @ mentions.
- As a automator or power user (P4), I want the following outcome: sessions are resumable, forkable, and checkpointed.
- As a solo full-stack or mobile developer (P1), I want the following outcome: a visible plan and enforced budgets prevent runaway work.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-006-01 | The agent loop shall stream model output, execute tool calls, feed results back, and be cancelable at any moment. | MUST | seed §4.4 |
| REQ-006-02 | The context manager shall count tokens, compact history without losing pinned context, and support @ mentions of files, folders, URLs, and earlier sessions. | MUST | seed §4.4 |
| REQ-006-03 | Sessions shall be resumable and forkable; workspace changes shall be checkpointed and undoable. | MUST | seed §4.4 |
| REQ-006-04 | The agent shall maintain a visible plan or task list and enforce step, token, cost, and time budgets. | MUST | seed §4.4 |
| REQ-006-05 | Recorded sessions shall be replayable deterministically for tests. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-006-01 | Given a running turn, when the user cancels, then streaming and tool execution stop within one second and the partial transcript is preserved. | REQ-006-01 | deterministic replay + cancel test |
| AC-006-02 | Given a context over budget, when compaction runs, then token counts are updated and pinned items plus resolved @ mentions remain present. | REQ-006-02 | deterministic replay + cancel test |
| AC-006-03 | Given a session, when resumed or forked, then the transcript and workspace checkpoint restore; a checkpoint can undo agent changes. | REQ-006-03 | deterministic replay + cancel test |
| AC-006-04 | Given a task, when running, then the plan is visible and exceeding any budget stops the turn with a report of the limit hit. | REQ-006-04 | deterministic replay + cancel test |
| AC-006-05 | Given a recorded session, when replayed with the mock provider, then the event sequence is identical. | REQ-006-05 | deterministic replay + cancel test |
| AC-006-06 | Given a long session, when compaction triggers, then pinned context and @ mentions survive and the token count drops below budget. | REQ-006-02 | context virtualization test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-006-01 | Cancel completes in at most 1 s. | Measured per test strategy and the feature plan |
| NFR-006-02 | The UI thread never blocks during a turn. | Measured per test strategy and the feature plan |
| NFR-006-03 | Compaction memory is bounded. | Measured per test strategy and the feature plan |
| NFR-006-04 | Replay is deterministic across runs. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Tool loop that never terminates.
- Very large tool output.
- Model refusal.
- Network loss mid-turn.
- Process tree ignores termination.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-006-01 | If a tool ignores cancellation, terminate its process tree, report the escalation, and keep the session usable. |
| REQ-006-02 | If compaction fails, stop the turn with a clear error and offer manual context trimming. |
| REQ-006-03 | If a checkpoint is missing, restore from git status, warn about what cannot be undone, and file an issue. |
| REQ-006-04 | If budget accounting is unavailable, apply a conservative step limit and warn the user. |
| REQ-006-05 | If non-determinism appears, quarantine the fixture, report the divergence, and file an issue. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Autonomous scheduling outside feature 015.
- Cross-user agent sharing.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Sub-agent budget defaults.]
- [NEEDS CLARIFICATION: Checkpoint storage location and retention.]

---
Traceability: REQ-006-01, REQ-006-02, REQ-006-03, REQ-006-04, REQ-006-05 -> AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
