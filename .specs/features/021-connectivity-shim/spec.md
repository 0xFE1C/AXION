# Feature 021 - Connectivity shim

Status: **Removed permanently (ADR-0026, 2026-12-01)** — the shim and cookie-web transport are gone; this folder is a historical tombstone with no active backlog items.
Milestone: M3 · Depends on: 004 · Personas: P1, P4, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

The shim turns a cookie-authenticated web surface into an OpenAI-compatible loopback endpoint using data-driven rules, so a provider with no usable API still has a working path.

## 2. Goals and non-goals

### Goals

- Loopback-only with a per-run bearer.
- Cookie jar, CSRF, origin headers, SSE re-framing.
- Rules updatable without a rebuild.
- Challenge solve-and-resume.

### Non-goals

- A public proxy service.
- Bypassing account bans.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: loopback-only with a per-run bearer.
- As a automator or power user (P4), I want the following outcome: cookie jar, CSRF, origin headers, SSE re-framing.
- As a constrained-environment user (P6), I want the following outcome: rules updatable without a rebuild.
- As a solo full-stack or mobile developer (P1), I want the following outcome: challenge solve-and-resume.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-021-01 | The shim shall run on loopback only, bind an ephemeral port, and require a per-run bearer token from the gateway. | MUST | seed §4.4 |
| REQ-021-02 | The shim shall persist cookies per account in a keychain-backed store, handle CSRF and origin headers, and re-frame SSE into the normalized event model. | MUST | seed §4.4 |
| REQ-021-03 | Shim rules (endpoints, selectors, header templates, transforms) shall be data files updatable by the capability file without a rebuild. | MUST | seed §4.4 |
| REQ-021-04 | The shim shall surface bot-challenge detection with a clear 'open browser and solve' action that resumes the turn afterwards. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-021-01 | Given the shim starts, when a client connects, then it binds only loopback on an ephemeral port and rejects requests without the per-run bearer. | REQ-021-01 | fixture replay + challenge flow |
| AC-021-02 | Given a cookie-authenticated surface, when a turn runs, then cookies persist per account, CSRF/origin headers are handled, and SSE is re-framed into normalized events. | REQ-021-02 | fixture replay + challenge flow |
| AC-021-03 | Given an updated rule set, when applied, then behavior changes without rebuilding AXION and invalid rules are rejected. | REQ-021-03 | fixture replay + challenge flow |
| AC-021-04 | Given a bot challenge, when detected, then the user sees a solve action and the turn resumes after the challenge clears. | REQ-021-04 | fixture replay + challenge flow |
| AC-021-05 | Given recorded shim fixtures, when replayed, then the normalized events are identical. | REQ-021-02, REQ-021-03 | fixture replay |
| AC-021-06 | Given a challenge fixture, when detected, then the solve-and-resume flow completes. | REQ-021-04 | challenge flow test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-021-01 | Loopback only. | Measured per test strategy and the feature plan |
| NFR-021-02 | No secret in rule files. | Measured per test strategy and the feature plan |
| NFR-021-03 | SSE re-framing latency within the S-10 budget. | Measured per test strategy and the feature plan |
| NFR-021-04 | Invalid rules never brick the shim. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Expired cookies.
- Cloudflare challenge.
- SSE keep-alive.
- Origin header mismatch.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-021-01 | If the port cannot bind, refuse to start and show the conflict with a retry. |
| REQ-021-02 | If a cookie or CSRF rule is unknown, refuse the run and show the missing rule. |
| REQ-021-03 | If rules are invalid, keep the last known good set and report the validation error. |
| REQ-021-04 | If the challenge cannot be solved, keep the turn queued and notify. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Public proxy.
- Ban bypass.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).
- A-049: cookie/localStorage/storageState capture is excluded; this feature is not shipped in v1.

## 12. Open questions

- [NEEDS CLARIFICATION: Shim threat model (ADR-0023).]
- [NEEDS CLARIFICATION: Rule format versioning.]

---
Traceability: REQ-021-01, REQ-021-02, REQ-021-03, REQ-021-04 -> AC-021-01, AC-021-02, AC-021-03, AC-021-04, AC-021-05, AC-021-06. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
