# Feature 013 - Skills and marketplace

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M8 · Depends on: 007 · Personas: P2, P4
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Skills package repeatable know-how in the open Agent Skills layout. The marketplace makes discovery and installation safe through publisher identity, signatures, and permission review.

## 2. Goals and non-goals

### Goals

- Open skill folder format, loaded on demand, editable in-app.
- Marketplace entries show publisher, signature, version, permissions.
- A skill never exceeds granted permissions and its scripts run sandboxed.

### Non-goals

- A paid marketplace.
- Executing arbitrary plugins outside the skill sandbox.

## 3. User stories

- As a knowledge worker (P2), I want the following outcome: open skill folder format, loaded on demand, editable in-app.
- As a automator or power user (P4), I want the following outcome: marketplace entries show publisher, signature, version, permissions.
- As a knowledge worker (P2), I want the following outcome: a skill never exceeds granted permissions and its scripts run sandboxed.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-013-01 | Skills shall follow the open Agent Skills layout (a folder with SKILL.md and resources), be loaded on demand, and be creatable and editable in-app. | MUST | seed §4.4 |
| REQ-013-02 | Marketplace entries shall show publisher identity, signature, version, and declared permissions; installation requires review; a skill can never exceed the user's granted permissions and its scripts run sandboxed. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-013-01 | Given a valid skill folder, when installed and invoked, then SKILL.md and resources load on demand; an invalid layout is rejected with a schema error. | REQ-013-01 | skill load + trust tests |
| AC-013-02 | Given a marketplace entry, when the user installs, then identity/signature/version/permissions are shown, review is required, and scripts run under the granted sandbox. | REQ-013-02 | skill load + trust tests |
| AC-013-03 | Given a skill that requests more permission than granted, when it runs, then the extra operation is denied and logged. | REQ-013-02 | permission-escalation test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-013-01 | Signature verification before execution. | Measured per test strategy and the feature plan |
| NFR-013-02 | Scripts sandboxed. | Measured per test strategy and the feature plan |
| NFR-013-03 | No silent install or update. | Measured per test strategy and the feature plan |
| NFR-013-04 | Skill load does not block the UI. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Revoked skill.
- Malicious script.
- Permission escalation.
- Offline marketplace cache.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-013-01 | If the layout is invalid, keep the skill disabled and show the exact schema violation and a fix link. |
| REQ-013-02 | If the signature cannot be verified, allow read-only inspection only and refuse execution. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Paid marketplace.
- Hosted skill execution.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- Resolved at G2 (2026-12-01): curated Git registry with signed entries for v1.
- [NEEDS CLARIFICATION: Skills trust model (ADR-0019).]

---
Traceability: REQ-013-01, REQ-013-02 -> AC-013-01, AC-013-02, AC-013-03. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
