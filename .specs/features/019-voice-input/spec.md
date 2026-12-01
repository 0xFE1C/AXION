# Feature 019 - Voice input

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M10 · Depends on: 001, 006 · Personas: P2, P3
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Push-to-talk and dictation with a local speech-to-text option, optional cloud engine, language auto-detect including Indonesian, and a visible recording indicator.

## 2. Goals and non-goals

### Goals

- Local STT by default.
- Optional cloud with explicit consent.
- Indonesian auto-detect.
- Always-visible recording indicator.

### Non-goals

- Always-on listening.
- Speaker identification.

## 3. User stories

- As a knowledge worker (P2), I want the following outcome: local STT by default.
- As a researcher or student (P3), I want the following outcome: optional cloud with explicit consent.
- As a knowledge worker (P2), I want the following outcome: indonesian auto-detect.
- As a researcher or student (P3), I want the following outcome: always-visible recording indicator.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-019-01 | Push-to-talk and dictation shall work with a local speech-to-text option and an optional provider option; language auto-detect shall include Indonesian; audio shall never leave the device unless the user selects a cloud engine; a visible recording indicator shall always be shown. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-019-01 | Given push-to-talk, when speaking, then local transcription inserts text, language auto-detect recognizes Indonesian, the indicator is visible, and no audio leaves the device unless cloud is chosen. | REQ-019-01 | local dictation test |
| AC-019-02 | Given the default configuration, when dictating, then no network request carries audio. | REQ-019-01 | network audit |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-019-01 | Recording indicator always visible. | Measured per test strategy and the feature plan |
| NFR-019-02 | No audio upload by default. | Measured per test strategy and the feature plan |
| NFR-019-03 | Dictation latency target set in the plan. | Measured per test strategy and the feature plan |
| NFR-019-04 | Microphone permission is explicit. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- No microphone.
- Noisy input.
- Language switch mid-sentence.
- Cloud selected but offline.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-019-01 | If local STT is unavailable, offer cloud with explicit consent or text input, and keep the indicator accurate. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Always-on listening.
- Speaker identification.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Local STT engine choice.]
- [NEEDS CLARIFICATION: Cloud provider choice.]

---
Traceability: REQ-019-01 -> AC-019-01, AC-019-02. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
