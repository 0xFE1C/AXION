# Feature 015 - Automations

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M8 · Depends on: 006, 008 · Personas: P2, P4
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Automations run stored workflows on schedules or events, headless, under a permission profile that cannot exceed what the user approved.

## 2. Goals and non-goals

### Goals

- Schedule, file-change, git, local-webhook, and manual triggers.
- Headless runs under a stored permission profile.
- Run history, notifications, retry policy, missed-run behavior.

### Non-goals

- Cloud scheduling.
- Cross-device triggers.

## 3. User stories

- As a knowledge worker (P2), I want the following outcome: schedule, file-change, git, local-webhook, and manual triggers.
- As a automator or power user (P4), I want the following outcome: headless runs under a stored permission profile.
- As a knowledge worker (P2), I want the following outcome: run history, notifications, retry policy, missed-run behavior.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-015-01 | Triggers shall include schedule, file change, git event, local webhook, and manual; runs shall execute headless under a stored permission profile that cannot exceed what the user approved. | MUST | seed §4.4 |
| REQ-015-02 | The system shall keep run history, notify on completion or failure, retry per policy, and define behavior for runs missed while the app was closed. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-015-01 | Given an automation, when a trigger fires, then it runs headless under the stored profile and any request beyond it is denied. | REQ-015-01 | headless automation run |
| AC-015-02 | Given completed and failed runs, when the user reviews history, then each run shows result, retries, and notification; missed runs follow the defined policy. | REQ-015-02 | headless automation run |
| AC-015-03 | Given a scheduled automation, when the app is closed at trigger time, then the missed-run policy executes on next launch. | REQ-015-02 | missed-run test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-015-01 | Headless permission cap. | Measured per test strategy and the feature plan |
| NFR-015-02 | Retry uses backoff. | Measured per test strategy and the feature plan |
| NFR-015-03 | History is durable. | Measured per test strategy and the feature plan |
| NFR-015-04 | A failing run cannot block other automations. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- App closed.
- Clock change or DST.
- Duplicate trigger.
- Permission profile revoked.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-015-01 | If a trigger source is unavailable, queue the intended run and notify with the reason. |
| REQ-015-02 | If notifications fail, persist the result in-app and show it on next launch. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Cloud scheduling.
- Third-party webhook hosting.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Missed-run default policy.]

---
Traceability: REQ-015-01, REQ-015-02 -> AC-015-01, AC-015-02, AC-015-03. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
