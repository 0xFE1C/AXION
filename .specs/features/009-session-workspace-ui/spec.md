# Feature 009 - Session workspace UI

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M1 · Depends on: 001, 003, 004 · Personas: P1, P2, P4
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

The transcript is the center. It must render every event type smoothly at 10k messages, and the composer and right dock must make context and work surfaces reachable without leaving the session.

## 2. Goals and non-goals

### Goals

- Virtualized transcript for text, reasoning, tools, diffs, approvals, artifacts, errors.
- Composer with @ context, / commands, attachments, drag-drop, voice, and chips.
- Right dock with Files, Changes, Terminal, Browser, Emulator, Tasks, Artifacts.

### Non-goals

- Multi-window editing.
- A full IDE layout.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: virtualized transcript for text, reasoning, tools, diffs, approvals, artifacts, errors.
- As a knowledge worker (P2), I want the following outcome: composer with @ context, / commands, attachments, drag-drop, voice, and chips.
- As a automator or power user (P4), I want the following outcome: right dock with Files, Changes, Terminal, Browser, Emulator, Tasks, Artifacts.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-009-01 | The transcript shall be virtualized and shall render text, collapsed reasoning, tool-call cards, diffs, approvals, artifacts, and errors. | MUST | seed §4.4 |
| REQ-009-02 | The composer shall support @ context, / commands, attachments, drag and drop, voice input, and visible mode, permission, and model chips. | MUST | seed §4.4 |
| REQ-009-03 | The right dock shall offer Files, Changes, Terminal, Browser, Emulator, Tasks, and Artifacts tabs, resizable and persistent per session. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-009-01 | Given a 10,000-message session, when the user scrolls, then only visible items render, all listed event types display, and scrolling meets the reference frame budget (target 60 fps, no dropped-frame spike longer than one frame). | REQ-009-01 | UI snapshot + virtualization test |
| AC-009-02 | Given a session, when composing, then @ context, / commands, attachments, drag-drop, voice, and the three chips are present and functional. | REQ-009-02 | UI snapshot + virtualization test |
| AC-009-03 | Given a session, when opening a dock tab, then the seven tabs exist, resize correctly, and their state persists per session. | REQ-009-03 | UI snapshot + virtualization test |
| AC-009-04 | Given 10k messages, when scrolled quickly, then frame rate stays within budget and no item flickers. | REQ-009-01 | virtualization performance test |
| AC-009-05 | Given a session restart, when reopened, then dock tab and size are restored. | REQ-009-03 | session persistence test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-009-01 | Scrolling at 10,000 messages meets the reference-hardware frame budget (target 60 fps) with no dropped-frame spikes longer than one frame. | Virtualization performance test (S-01) |
| NFR-009-02 | Composer input latency under 100 ms. | Measured per test strategy and the feature plan |
| NFR-009-03 | Dock state persists per session. | Measured per test strategy and the feature plan |
| NFR-009-04 | Streaming content does not reset scroll position unless the user is at the bottom. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Streaming while scrolled up.
- Very large diff.
- Many open tabs.
- Voice unavailable.
- Dock on a narrow window.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-009-01 | If virtualization is unavailable, paginate with a 'load more' control and state the limitation. |
| REQ-009-02 | If voice or attachments are unavailable, keep the action visible with a reason and a keyboard path. |
| REQ-009-03 | If a tab backend is unavailable, show an explanatory empty state with a setup action. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Multi-window.
- Full IDE replacement.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Dock detach/split scope.]
- [NEEDS CLARIFICATION: Voice engine choice (feature 019).]

---
Traceability: REQ-009-01, REQ-009-02, REQ-009-03 -> AC-009-01, AC-009-02, AC-009-03, AC-009-04, AC-009-05. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
