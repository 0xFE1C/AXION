# Feature 024 - Provider Connection Playbooks

Status: **Draft (CR-001, post-G4 scope change)** · Owner: product · Last updated: 2026-12-01
Milestone: M3 · Depends on: 005, 021 · Personas: P1, P2, P4, P6
Source: owner request 2026-12-01 · Related: [feature 005](../005-account-connections/spec.md), [provider map](../../research/provider-compliance.md)

## 1. Overview and context

The eight-level ladder is only useful if an implementer can execute each level for a specific
provider. This feature ships one **connection playbook per provider** with exact steps, credential
locations, endpoints, headers/scopes, model IDs, verification, fallback, status, disclosure, and
sources. Kimi and Z.ai are supported in v1 but are not release-blocking.

## 2. Goals and non-goals

### Goals

- One playbook per supported provider, including OpenAI/ChatGPT, Google/Gemini/Antigravity,
  Anthropic/Claude, Kimi/Moonshot, Z.ai/GLM, GitHub Copilot, OpenRouter, Token Harbor, Ollama.
- Every implemented level has a verification step or fixture and a fallback.
- Kimi supports Kimi web subscription (L6/L7) and Moonshot API (L2).
- Z.ai supports Z.ai web (L6/L7) and GLM API (L2).
- The Connection Center renders the playbook and the implementing agent can follow it without guessing.

### Non-goals

- Bypassing provider access controls or bans.
- Resale or pooling of subscriptions.
- Claiming a live-verified level without a recorded test.

## 3. User stories

- As a solo developer (P1), I want one page per provider that tells me exactly how to connect, so I do not reverse-engineer it.
- As a power user (P4), I want the ladder, credentials, endpoints, verification, and fallback in one place.
- As a constrained-environment user (P6), I want the manual/fallback path documented when automation fails.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-024-01 | Each supported provider shall have a playbook with products, an L0-L7 matrix, exact steps, credential locations, endpoints/protocols, model IDs, verification, status, disclosure, and sources. | MUST | owner request 2026-12-01 |
| REQ-024-02 | Every step shall cite a primary source with an access date; unverifiable steps shall be marked `[NEEDS CLARIFICATION]`, never invented. | MUST | seed 1.5 |
| REQ-024-03 | Kimi shall support the Moonshot API (L2) and Kimi Code CLI/ACP (L3); Kimi web (L6/L7) only where documented and compliant. Z.ai shall support the GLM API (L2); Z.ai web is marked ToS-prohibited and is not shipped by default. Other levels only when documented. | MUST | owner 2026-12-01; R03a |
| REQ-024-04 | Each playbook shall include a diagnostics checklist and a verification command or fixture per implemented level; a missing step shall produce a blocked report and the next ladder path. | MUST | seed 1.7/8.7 |
| REQ-024-05 | The Connection Center shall render playbook status, last-verified date, instructions card, try-next-level, and wire-it-yourself; Kimi and Z.ai shall be marked supported but not release-blocking in v1. | MUST | owner 2026-12-01 |
| REQ-024-06 | Playbooks shall mark ToS-prohibited levels explicitly and never present them as compliant; Antigravity shall be connected via ACP/headless only, never by token extraction. | MUST | R03a |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-024-01 | Given a supported provider, when the playbook is checked, then it contains products, the L0-L7 table, credential locations, verification, fallback, disclosure, and sources. | REQ-024-01 | doc test |
| AC-024-02 | Given Kimi or Z.ai, when the playbook is read, then the API path is documented, the web path is documented or marked unknown/prohibited, and every unknown is marked. | REQ-024-02, REQ-024-03 | doc test + review |
| AC-024-03 | Given Moonshot or GLM API credentials in a test fixture, when a stream runs, then normalized events are produced. | REQ-024-03 | contract fixture |
| AC-024-04 | Given the playbook set, when a secret scan runs, then no credential, cookie, or token value is present. | REQ-024-01, REQ-024-02 | secret scan |
| AC-024-05 | Given the release provider list, when rendered, then Kimi and Z.ai are supported but not release-blocking, and the provider map matches. | REQ-024-05 | doc test + UI test |
| AC-024-06 | Given Antigravity or Z.ai, when the playbook renders, then prohibited levels are labeled and the compliant path (ACP/API) is shown. | REQ-024-06 | doc test + review |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-024-01 | Every playbook is re-verified within 30 days before a release. | Release checklist |
| NFR-024-02 | A verification step completes in under 60 seconds or reports a timeout with a next action. | Playbook test |
| NFR-024-03 | Playbooks contain no secrets. | Secret scan |
| NFR-024-04 | Playbooks are versioned with the capability file. | Schema test |

## 7. Edge cases and failure modes

- Region split (.cn vs international) with different endpoints or accounts.
- Provider UI change breaks a shim selector.
- Model ID deprecation.
- Bot challenge during web login.
- API key rotation or revocation.
- Missing or unreadable local credential store.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-024-01 | Ship the playbook with explicit unknowns and the closest working level; never leave an empty page. |
| REQ-024-02 | Mark the step `[NEEDS CLARIFICATION]`, link the source, and open an issue. |
| REQ-024-03 | If web is blocked, keep the API path; if API is blocked, keep the browser path; if both fail, manual capture + disclosure. |
| REQ-024-04 | Run diagnostics and move to the next ladder level; show the failing step. |
| REQ-024-05 | Show the supported status and the next action; never hide the provider. |

## 9. Security and privacy considerations

All provider content is untrusted data. Credentials live only in the keychain; playbooks contain
locations and formats, never values. Web paths run in the isolated browser profile and require the
non-official-level disclosure. Kimi and Z.ai are marked supported, not release-blocking, until an
S-09 test exists.

## 10. Out of scope

Resale/pooling, ban bypass, live account testing in CI without credentials, and provider-specific
feature parity beyond chat/tools/streaming.

## 11. Assumptions

- A-019 platforms; A-021 license; A-024 Anthropic stance; A-030 rotation.
- Kimi and Z.ai are supported but not release-blocking in v1 (A-042).
- Z.ai web is ToS-prohibited and is not shipped by default (A-044).
- Antigravity is L3-only (ACP/headless); token extraction is prohibited (A-045).
- The Kimi API is pay-as-you-go; Kimi Code is a separate product (A-046).
- Playbooks are living documents re-verified before each release.

## 12. Open questions

- [NEEDS CLARIFICATION: Kimi Code OAuth token filename inside ~/.kimi-code/.]
- [NEEDS CLARIFICATION: Z.ai rate-limit tiers and the China-host base URL.]
- [NEEDS CLARIFICATION: Antigravity keyring entry naming and token lifetime.]
- [NEEDS CLARIFICATION: Token Harbor API details (deferred to G3).]

---
Traceability: REQ-024-01..06 -> AC-024-01..06. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
