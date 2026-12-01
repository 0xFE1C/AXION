# Feature 022 - Custom adapters

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M3 · Depends on: 004 · Personas: P1, P4, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

When a built-in provider breaks, the user can wire a provider in-app with a base URL, header template, body transform, and response mapping, test it, and share it without secrets.

## 2. Goals and non-goals

### Goals

- Define an adapter in-app with a live test.
- Export/import JSON without secrets.
- Prefilled 'wire it yourself' path.

### Non-goals

- Arbitrary code execution in templates.
- Hosted adapter registry.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: define an adapter in-app with a live test.
- As a automator or power user (P4), I want the following outcome: export/import JSON without secrets.
- As a constrained-environment user (P6), I want the following outcome: prefilled 'wire it yourself' path.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-022-01 | The user shall define a provider with base URL, method, header template, body transform, and response mapping in-app, with a live test button. | MUST | seed §4.4 |
| REQ-022-02 | Custom adapters shall be exportable and importable as JSON and shareable without secrets. | MUST | seed §4.4 |
| REQ-022-03 | When a built-in provider is broken, the UI shall offer 'wire it yourself' prefilled with the last known good template. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-022-01 | Given a custom adapter, when the user runs the live test, then a streaming turn completes and errors name the failing step. | REQ-022-01 | custom adapter streaming + restart |
| AC-022-02 | Given an adapter, when exported, then the JSON contains no secrets and imports to an equivalent adapter. | REQ-022-02 | custom adapter streaming + restart |
| AC-022-03 | Given a broken built-in provider, when the user opens the action, then the custom-adapter form is prefilled with the last known good template. | REQ-022-03 | custom adapter streaming + restart |
| AC-022-04 | Given a custom adapter built in the UI, when it streams and the app restarts, then it still streams. | REQ-022-01, REQ-022-02 | restart persistence test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-022-01 | No secrets in exports. | Measured per test strategy and the feature plan |
| NFR-022-02 | Template evaluation is declarative and bounded. | Measured per test strategy and the feature plan |
| NFR-022-03 | Invalid adapters cannot crash the gateway. | Measured per test strategy and the feature plan |
| NFR-022-04 | Live test timeout is bounded. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Unknown auth scheme.
- Streaming parse mismatch.
- Expired token.
- Malformed template.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-022-01 | If the live test fails, show the failing step and prefill the template from the last known good configuration. |
| REQ-022-02 | If secrets are present, strip them, require re-entry, and show what was removed. |
| REQ-022-03 | If no template exists, start from the closest provider and link the documentation. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Arbitrary code execution.
- Hosted adapter registry.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Custom adapter format (ADR-0024).]

---
Traceability: REQ-022-01, REQ-022-02, REQ-022-03 -> AC-022-01, AC-022-02, AC-022-03, AC-022-04. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
