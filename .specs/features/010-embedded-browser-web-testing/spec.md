# Feature 010 - Embedded browser and web testing

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M5 · Depends on: 007, 008, 009 · Personas: P1, P2
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

A controllable browser lets the agent build and test web apps inside AXION. Frames stream into the dock; the agent can inspect and operate the page; the user can take over instantly.

## 2. Goals and non-goals

### Goals

- Managed Chromium via CDP with installed-browser fallback.
- Full agent tool surface for navigation and inspection.
- Responsive screenshot matrix and flow recording.
- Safety: isolation, untrusted content, visible control, takeover.

### Non-goals

- A public browser-automation service.
- Browser extension store.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: managed Chromium via CDP with installed-browser fallback.
- As a knowledge worker (P2), I want the following outcome: full agent tool surface for navigation and inspection.
- As a solo full-stack or mobile developer (P1), I want the following outcome: responsive screenshot matrix and flow recording.
- As a knowledge worker (P2), I want the following outcome: safety: isolation, untrusted content, visible control, takeover.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-010-01 | The system shall provide a browser view docked inside AXION, backed by a managed Chromium (downloaded with consent) controlled through CDP; the final approach is an ADR after spike S-02. | MUST | seed §4.4 |
| REQ-010-02 | Agent browser tools shall cover navigate, back/forward, click, type, press key, hover, scroll, select, upload, wait-for, screenshots, accessibility-tree snapshot, DOM query, console and network logs, tabs, and permission-gated script/cookies/storage. | MUST | seed §4.4 |
| REQ-010-03 | Responsive testing shall support device profiles and custom sizes with pixel ratio, touch emulation, user agent, and orientation, and one command shall capture a screenshot matrix with a layout-issue report. | MUST | seed §4.4 |
| REQ-010-04 | Flow testing shall record and replay user flows (login, forms, checkout) and export them as test scripts; test credentials come from a secrets vault the agent references by name but cannot read. | MUST | seed §4.4 |
| REQ-010-05 | Safety: one isolated browser profile per workspace; domain rules tied to the permission mode; page content treated as untrusted; a visible 'AI is controlling' indicator; the user can take over at any moment by clicking in the view. | MUST | seed §4.4 |
| REQ-010-06 | Frames shall stream into the Slint view at 24 fps or better at 720p, with mouse, keyboard, wheel, and IME forwarding and input latency under 100 ms on reference hardware. | MUST | seed §4.4 |
| REQ-010-07 | The system shall detect local dev-server URLs from project run commands, open them in the browser view, and refresh on change. | MUST | seed §4.4 |
| REQ-010-08 | When a managed Chromium cannot be downloaded or launched, the system shall fall back to the user's installed Chrome, Edge, or Chromium before reporting failure. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-010-01 | Given consent, when the browser dock opens, then a managed Chromium streams into the dock and is controlled through CDP. | REQ-010-01 | browser dock + responsive matrix |
| AC-010-02 | Given a loaded page, when the agent invokes each listed tool, then it succeeds with the declared permission and returns the expected data. | REQ-010-02 | browser dock + responsive matrix |
| AC-010-03 | Given a project, when the matrix runs, then screenshots across profiles are produced and a layout-issue report is generated. | REQ-010-03 | browser dock + responsive matrix |
| AC-010-04 | Given a recorded flow, when replayed, then it completes and exports a test script; the agent references credentials by name and never sees values. | REQ-010-04 | browser dock + responsive matrix |
| AC-010-05 | Given agent control, when active, then the indicator is visible, the profile is workspace-isolated, and a click in the view transfers control. | REQ-010-05 | browser dock + responsive matrix |
| AC-010-06 | Given the dock, when streaming, then measured frame rate is at least 24 fps at 720p and input latency is under 100 ms. | REQ-010-06 | browser dock + responsive matrix |
| AC-010-07 | Given a run command that starts a server, when the server is ready, then its URL opens in the browser view and refreshes on file change. | REQ-010-07 | browser dock + responsive matrix |
| AC-010-08 | Given managed Chromium is unavailable, when the dock opens, then an installed browser is used and labeled as the fallback. | REQ-010-08 | browser dock + responsive matrix |
| AC-010-09 | Given the agent builds a page, when tested at five viewports, then it logs in through a recorded flow and reports issues. | REQ-010-03, REQ-010-04 | end-to-end web demo |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-010-01 | At least 24 fps at 720p. | Measured per test strategy and the feature plan |
| NFR-010-02 | Input latency under 100 ms. | Measured per test strategy and the feature plan |
| NFR-010-03 | One profile per workspace. | Measured per test strategy and the feature plan |
| NFR-010-04 | Untrusted page content never gains user authority. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Bot challenge.
- Popup window.
- File download.
- IME composition.
- Browser crash mid-flow.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-010-01 | If the managed Chromium cannot be downloaded or launched, fall back to the installed Chrome/Edge/Chromium before reporting failure. |
| REQ-010-02 | If a CDP domain is unavailable, expose the working subset and label each missing tool with its reason. |
| REQ-010-03 | If a profile cannot be captured, mark it skipped, keep the others, and report the reason. |
| REQ-010-04 | If replay is flaky, add waits/selectors, store the trace, and never read secret values. |
| REQ-010-05 | If takeover by clicking is impossible, stop agent control and hand over a fresh tab. |
| REQ-010-06 | If the budget is missed, lower resolution or frame rate, show a warning, and file a performance issue. |
| REQ-010-07 | If detection fails, offer manual URL entry and a refresh button. |
| REQ-010-08 | If no browser exists, show install guidance and an issue link. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Browser extension store.
- Public automation service.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Bundled versus installed browser (open decision #6).]
- [NEEDS CLARIFICATION: Reference hardware (open decision #7).]
- [NEEDS CLARIFICATION: ADR-0010/0011. ADR-0010 must select managed Chromium/CDP as primary; the current compositor default (Wry) conflicts with CDP-based tools (R06).]

---
Traceability: REQ-010-01, REQ-010-02, REQ-010-03, REQ-010-04, REQ-010-05, REQ-010-06, REQ-010-07, REQ-010-08 -> AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
