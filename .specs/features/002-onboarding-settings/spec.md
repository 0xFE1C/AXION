# Feature 002 - Onboarding and settings

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M0 · Depends on: 001 · Personas: P1, P2, P5, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

A five-step wizard must get any machine to a working first turn, including machines with no API key and no subscription. Settings must stay exportable without secrets.

## 2. Goals and non-goals

### Goals

- Onboarding is skippable, resumable, and re-runnable.
- A provider connection test always ends in success or an actionable next step.
- Runtime downloads require explicit consent with size, source, checksum, and license.
- A machine with only Ollama reaches a working local turn.

### Non-goals

- An AXION account or hosted profile.
- Billing or subscription resale.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: onboarding is skippable, resumable, and re-runnable.
- As a knowledge worker (P2), I want the following outcome: a provider connection test always ends in success or an actionable next step.
- As a privacy-focused user (P5), I want the following outcome: runtime downloads require explicit consent with size, source, checksum, and license.
- As a constrained-environment user (P6), I want the following outcome: a machine with only Ollama reaches a working local turn.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-002-01 | The five-step wizard shall be skippable, resumable, and re-runnable from Settings. | MUST | seed §4.4 |
| REQ-002-02 | When the user adds a provider, the wizard shall run a connection test and show a clear success or an actionable next step. | MUST | seed §4.4 |
| REQ-002-03 | Before any runtime download, the system shall show size, source, checksum, and license, require explicit consent, and check disk space and hardware virtualization support. | MUST | seed §4.4 |
| REQ-002-04 | Settings export shall exclude secrets; all 11 bundled UI locales shall be first-class at launch. | MUST | seed §4.4; G2 2026-12-01 |
| REQ-002-05 | When the machine has no API key and no subscription, the wizard shall offer an Ollama-first path with a hardware capability check and a local-model picker. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-002-01 | Given onboarding is incomplete, when the user closes at any step, then reopening resumes at that step and Settings can rerun from step 1. | REQ-002-01 | onboarding end-to-end test |
| AC-002-02 | Given a provider form, when submitted, then a test runs and shows success with available models or an actionable next step within 10 s, or a timeout with retry. | REQ-002-02 | onboarding end-to-end test |
| AC-002-03 | Given a runtime download, when the user proceeds, then size/source/checksum/license are shown, consent is recorded, and disk and virtualization checks run before download starts. | REQ-002-03 | onboarding end-to-end test |
| AC-002-04 | Given a settings export, when generated, then a secret scan finds no credentials and all 11 bundled locales are available and pass string and layout QA. | REQ-002-04 | onboarding end-to-end test + locale QA matrix |
| AC-002-05 | Given no key and no subscription, when onboarding completes, then a hardware check and curated model picker lead to a working local turn. | REQ-002-05 | onboarding end-to-end test |
| AC-002-06 | Given only Ollama is available, when onboarding runs end-to-end, then the user reaches a working local turn. | REQ-002-05, REQ-002-02 | onboarding end-to-end |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-002-01 | Typical onboarding completes in under 5 minutes. | Measured per test strategy and the feature plan |
| NFR-002-02 | Connection test timeout is at most 10 s. | Measured per test strategy and the feature plan |
| NFR-002-03 | No secret appears in an export, log, or screenshot. | Measured per test strategy and the feature plan |
| NFR-002-04 | All 11 bundled locales pass UI string and layout QA at launch. | Locale QA matrix |

## 7. Edge cases and failure modes

- Keychain unavailable.
- Ollama installed but not running.
- Disk full.
- Corporate proxy.
- Wizard interrupted during a download.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-002-01 | If persistence fails, keep the answers in memory for the session and offer export/import of the answers. |
| REQ-002-02 | If the test endpoint is blocked, offer the next ladder level and the manual-capture instructions card. |
| REQ-002-03 | If checks fail, offer software emulation and physical device (Android) or remote/cloud (iOS) with a visible warning. |
| REQ-002-04 | If a setting cannot be exported safely, omit it and list it in the export manifest with the reason. |
| REQ-002-05 | If no local model can run, offer a guided install plan and keep offline file, document, git, and terminal workflows available. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Account system.
- Billing.
- Marketplace of preconfigured team profiles.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).
- G2 decision (2026-12-01): all 11 bundled locales are first-class at launch; telemetry is off by default and opt-in.

## 12. Open questions

- Resolved at G2 (2026-12-01): telemetry off by default and opt-in; all 11 bundled locales are first-class at launch.

---
Traceability: REQ-002-01, REQ-002-02, REQ-002-03, REQ-002-04, REQ-002-05 -> AC-002-01, AC-002-02, AC-002-03, AC-002-04, AC-002-05, AC-002-06. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
