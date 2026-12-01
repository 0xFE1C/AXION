# Feature 008 - Permissions, sandbox, and kill switch

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M2 · Depends on: none · Personas: P1, P2, P5, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Permissions decide what the agent may do; the sandbox enforces it at the OS level; the kill switch stops everything within one second. Full per-OS sandbox hardening lands at M4.

## 2. Goals and non-goals

### Goals

- Allow/ask/deny rules with scopes
- Approval dialogs show exact command, diff, or URL
- OS-level confinement plus egress allowlist
- Kill switch stops all work within one second and reports

### Non-goals

- EDR/antivirus integration.
- Network-level parental controls.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: allow/ask/deny rules with scopes
- As a knowledge worker (P2), I want the following outcome: approval dialogs show exact command, diff, or URL
- As a privacy-focused user (P5), I want the following outcome: oS-level confinement plus egress allowlist
- As a constrained-environment user (P6), I want the following outcome: kill switch stops all work within one second and reports

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-008-01 | Permission rules shall be allow, ask, or deny per tool with scopes (path globs, domains, command patterns). | MUST | seed §4.4 |
| REQ-008-02 | Approval dialogs shall show the exact command, diff, or URL; 'always allow' shall be scoped and revocable. | MUST | seed §4.4 |
| REQ-008-03 | Shell execution shall run in an OS sandbox (Landlock and seccomp on Linux, Seatbelt on macOS, restricted token or AppContainer on Windows) with a network egress allowlist. | MUST | seed §4.4 |
| REQ-008-04 | The kill switch shall stop everything within one second and report what was stopped. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-008-01 | Given a tool call, when evaluated, then the matching scoped rule decides and the decision is logged. | REQ-008-01 | sandbox suite + kill-switch timing |
| AC-008-02 | Given an ask decision, when the dialog appears, then it shows the exact command, diff, or URL and the scoped 'always allow' can be revoked. | REQ-008-02 | sandbox suite + kill-switch timing |
| AC-008-03 | Given shell execution, when it runs, then the platform sandbox and egress allowlist apply and the UI states the exact guarantee. | REQ-008-03 | sandbox suite + kill-switch timing |
| AC-008-04 | Given running agents, tools, emulators, and browser sessions, when the kill switch fires, then all stop within one second and a report lists what was stopped. | REQ-008-04 | sandbox suite + kill-switch timing |
| AC-008-05 | Given the escape-attempt suite, when each attempt runs, then the sandbox blocks it and the audit log records it. | REQ-008-03 | sandbox escape suite |
| AC-008-06 | Given the kill switch is triggered, when timing is measured, then everything stops in at most 1 s. | REQ-008-04 | kill-switch timing test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-008-01 | Kill switch at most 1 s. | Measured per test strategy and the feature plan |
| NFR-008-02 | Audit log is append-only. | Measured per test strategy and the feature plan |
| NFR-008-03 | No secret in the audit log. | Measured per test strategy and the feature plan |
| NFR-008-04 | Sandbox guarantee text matches the platform capability. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Detached child process.
- Emulator or browser process tree.
- Sandbox unavailable.
- Rule conflict.
- User revokes an always-allow.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-008-01 | If a rule cannot be evaluated, default to deny and ask the user. |
| REQ-008-02 | If a diff cannot be rendered, show the raw command and file path and require explicit confirmation. |
| REQ-008-03 | If the sandbox is unavailable, run with a plain-language warning, require Full Access, and file an issue. |
| REQ-008-04 | If a process ignores termination, escalate to forced termination and report the measured delay. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- EDR integration.
- Network parents controls.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- Per-OS minimums are decided at G0 (A-019): Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+.
- [NEEDS CLARIFICATION: Sandbox strategy details (ADR-0009).]

---
Traceability: REQ-008-01, REQ-008-02, REQ-008-03, REQ-008-04 -> AC-008-01, AC-008-02, AC-008-03, AC-008-04, AC-008-05, AC-008-06. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
