# Feature 023 - Degradation and continuity

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M4 · Depends on: 004, 005, 006 · Personas: P1, P2, P5, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

When every level and account fails, the turn is preserved, queued, and optionally continued by a local model. Switching level, account, or provider never rebuilds the transcript.

## 2. Goals and non-goals

### Goals

- Preserve and queue turns when all providers fail.
- Offer local-model continuation.
- Keep offline tools working.
- Retry queued turns when connectivity returns.

### Non-goals

- Cloud synchronization.
- Offline model downloads without consent.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: preserve and queue turns when all providers fail.
- As a knowledge worker (P2), I want the following outcome: offer local-model continuation.
- As a privacy-focused user (P5), I want the following outcome: keep offline tools working.
- As a constrained-environment user (P6), I want the following outcome: retry queued turns when connectivity returns.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-023-01 | When all levels and accounts fail, the turn shall be preserved and queued, and the session shall offer a local-model continuation. | MUST | seed §4.4 |
| REQ-023-02 | Switching level, account, or provider mid-session shall keep the transcript, tool history, and checkpoints. | MUST | seed §4.4 |
| REQ-023-03 | Offline mode shall keep file, document, git, and terminal tools fully functional. | MUST | seed §4.4 |
| REQ-023-04 | Queued turns shall retry automatically when connectivity returns, with the user notified of the resolution. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-023-01 | Given all providers fail, when a turn is sent, then it is preserved in the queue and a local-model continuation is offered. | REQ-023-01 | network-pull end-to-end |
| AC-023-02 | Given a mid-session switch, when it completes, then transcript, tool history, and checkpoints remain and any lossy conversion is marked. | REQ-023-02 | network-pull end-to-end |
| AC-023-03 | Given no network, when the user works offline, then file, document, git, and terminal tools remain fully functional. | REQ-023-03 | network-pull end-to-end |
| AC-023-04 | Given a queued turn and returning connectivity, when retry runs, then the turn completes and the user is notified. | REQ-023-04 | network-pull end-to-end |
| AC-023-05 | Given a network pull mid-turn, when it happens, then the turn is queued, the local model continues, and the turn completes on reconnect. | REQ-023-01, REQ-023-04 | network-pull end-to-end |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-023-01 | No turn is dropped. | Measured per test strategy and the feature plan |
| NFR-023-02 | Retry uses backoff. | Measured per test strategy and the feature plan |
| NFR-023-03 | Degradation is visible, never silent. | Measured per test strategy and the feature plan |
| NFR-023-04 | Offline tools work without network calls. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Partial connectivity.
- Expired credentials on reconnect.
- Local model out of memory.
- User closes the app with queued turns.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-023-01 | If no local model is configured, keep the queue and notify with setup guidance. |
| REQ-023-02 | If a conversion is lossy, preserve the original alongside the converted view and mark the difference. |
| REQ-023-03 | If a tool requires network, show an offline state and a queued action. |
| REQ-023-04 | If retry fails, keep the queue, show diagnostics, and do not drop the turn. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Cloud sync.
- Offline model downloads without consent.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Turn queue and degradation policy (ADR-0025).]

---
Traceability: REQ-023-01, REQ-023-02, REQ-023-03, REQ-023-04 -> AC-023-01, AC-023-02, AC-023-03, AC-023-04, AC-023-05. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
