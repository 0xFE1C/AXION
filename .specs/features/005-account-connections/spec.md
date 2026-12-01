# Feature 005 - Account connections and subscription modes

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M3 · Depends on: 004, 021 · Personas: P1, P2, P4, P5, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

The Connection Center makes the supported ladder (L0–L5) visible and operable. A subscription connection must work, fall back automatically, and never lose the session when a level breaks.

## 2. Goals and non-goals

### Goals

- Every provider shows all supported levels (L0–L5) with status, source, date, and health.
- A failing level falls back automatically without losing the transcript.
- Credential reuse is read-only and keeps the source application working.
- Manual capture works within 60 seconds of pasting.
- Tokens live only in the OS keychain and are redacted everywhere.

### Non-goals

- Pooling subscriptions across users.
- Resale of provider access.
- Waiting for provider blessing before shipping a working path.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: every provider shows all supported levels (L0–L5) with status, source, date, and health.
- As a knowledge worker (P2), I want the following outcome: a failing level falls back automatically without losing the transcript.
- As a automator or power user (P4), I want the following outcome: credential reuse is read-only and keeps the source application working.
- As a privacy-focused user (P5), I want the following outcome: manual capture works within 60 seconds of pasting.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-005-01 | A Connection Center shall list every provider with all supported levels (L0–L5), each carrying a status badge, a source link, a last-verified date, and a health state. | MUST | seed §4.4; ADR-0026 |
| REQ-005-02 | Subscription modes shall implement the ladder and fall back to the next level automatically when a level breaks, without losing the session. | MUST | seed §4.4 |
| REQ-005-03 | Credential reuse shall read the source store read-only, refresh through the provider's own endpoint, and re-read on rotation, so the source application keeps working. | MUST | seed §4.4 |
| REQ-005-04 | Guided manual capture shall provide per-provider instructions, a paste box, format validation, and a verify action; a captured credential shall be usable within 60 seconds of pasting. | MUST | seed §4.4 |
| REQ-005-05 | Reimplemented OAuth shall use PKCE with a loopback redirect; all constants, header fingerprints, and shim rules shall live in a signed, remotely updatable capability file. | MUST | seed §4.4 |
| REQ-005-06 | Request fingerprints shall be configurable per provider and level, and versioned. | MUST | seed §4.4 |
| REQ-005-07 | The system shall support multiple accounts per provider, automatic rotation on hard quota exhaustion only (not on transient 429 rate limits), per-session pinning, and a visible indicator of the serving account. | MUST | seed §4.4; G2 2026-12-01 |
| REQ-005-08 | When a level fails with an auth error, the system shall run diagnostics (token validity, expiry, endpoint, fingerprint, quota, provider status, bot challenge) and show the failing step plus the next attempt. | MUST | seed §4.4 |
| REQ-005-09 | Before enabling a non-official level, the system shall show a plain-language disclosure: what is reused, the ToS risk, and that it may break without notice. | MUST | seed §4.4 |
| REQ-005-10 | Tokens shall live only in the OS keychain, refresh in the background, be redacted everywhere, and be revoked on logout with forced re-login on invalid_grant. | MUST | seed §4.4 |
| REQ-005-11 | Level L3 shall exist; L6 and L7 are removed permanently (ADR-0026). Manual capture (L2) is the floor. | MUST | seed §4.4; CR-002 |
| REQ-005-12 | The Connection Center shall show a health dashboard with the last probe result per provider and level and shall demote failing levels automatically. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-005-01 | Given a provider, when the Connection Center opens, then all supported levels (L0–L5) are listed with badge, source link, last-verified date, and health state. | REQ-005-01 | per-level fixtures + forced-failure fallback |
| AC-005-02 | Given a failing level and a healthy lower level, when a turn runs, then the lower level serves it and the transcript and tool history remain intact. | REQ-005-02 | per-level fixtures + forced-failure fallback |
| AC-005-03 | Given a source credential store, when AXION imports it, then the source file is byte-identical afterwards and the source application still authenticates. | REQ-005-03 | per-level fixtures + forced-failure fallback |
| AC-005-04 | Given a pasted credential, when validation succeeds, then a turn can use it within 60 seconds; invalid input shows a specific format error. | REQ-005-04 | per-level fixtures + forced-failure fallback |
| AC-005-05 | Given L4 is enabled, when authentication runs, then PKCE with a loopback redirect is used and every constant comes from the signed capability file. | REQ-005-05 | per-level fixtures + forced-failure fallback |
| AC-005-06 | Given a provider and level, when a request is built, then the versioned fingerprint table is applied and the applied version is logged redacted. | REQ-005-06 | per-level fixtures + forced-failure fallback |
| AC-005-07 | Given two accounts, when the active account exhausts its hard quota, then the other serves the turn and the UI shows which account served it. | REQ-005-07 | per-level fixtures + forced-failure fallback |
| AC-005-08 | Given an auth failure, when diagnostics open, then each diagnostic shows pass/fail with timestamps, the failing step, and the next attempt. | REQ-005-08 | per-level fixtures + forced-failure fallback |
| AC-005-09 | Given a non-official level, when the user enables it, then the disclosure is shown, acknowledged, and recorded in the audit log. | REQ-005-09 | per-level fixtures + forced-failure fallback |
| AC-005-10 | Given any token, when stored, logged, or displayed, then it exists only in the keychain and appears redacted in all logs, transcripts, and screenshots; invalid_grant forces re-login. | REQ-005-10 | per-level fixtures + forced-failure fallback |
| AC-005-11 | Given a provider with no usable HTTP API, when configured, then the L3 subprocess path is selectable; cookie/web paths are absent with a stated reason. | REQ-005-11 | per-level fixtures + forced-failure fallback |
| AC-005-12 | Given probe results, when a level fails, then the dashboard demotes it and shows the last probe time and reason. | REQ-005-12 | per-level fixtures + forced-failure fallback |
| AC-005-13 | Given fixtures for each level, when replayed, then each level produces the expected normalized events. | REQ-005-02, REQ-005-11 | per-level fixtures |
| AC-005-14 | Given a forced failure at the highest healthy level, when a turn runs, then the next level serves it and the session survives. | REQ-005-02, REQ-005-08 | forced-failure fallback test |
| AC-005-15 | Given two accounts, when the active account exhausts its hard quota, then rotation occurs once and the indicator updates; a transient 429 does not rotate. | REQ-005-07 | two-account rotation test |
| AC-005-16 | Given a credential imported from another app, when the source app is used afterwards, then it still works and its store is unchanged. | REQ-005-03 | source-client integrity test |
| AC-005-17 | Given the release provider list, when CI runs, then every listed provider has at least one green level. | REQ-005-01, REQ-005-02 | release connectivity gate |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-005-01 | Fallback decision completes in <2 s after a failure. | Measured per test strategy and the feature plan |
| NFR-005-02 | Credential import never mutates the source store. | Measured per test strategy and the feature plan |
| NFR-005-03 | A secret scan of logs, transcripts, and screenshots finds no token. | Measured per test strategy and the feature plan |
| NFR-005-04 | Health probes are opt-in and inspectable. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Expired refresh token.
- 429 versus hard quota exhaustion.
- Bot challenge during login.
- Account ban or restriction.
- Clock skew affecting token expiry.
- Keychain locked.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-005-01 | If a level is unknown, show 'untested' with a 'try now' action and a documentation link. |
| REQ-005-02 | If every level fails, preserve and queue the turn and offer local-model continuation (feature 023). |
| REQ-005-03 | If the format is unknown or cannot be read safely, instruct manual capture (L2) and never modify the source. |
| REQ-005-04 | If the validation endpoint is down, offer 'save and retry' plus diagnostics instead of discarding the credential. |
| REQ-005-05 | If client registration is unavailable, fall back to L2 or L3 and label L4 as unavailable with the reason. |
| REQ-005-06 | If the fingerprint is unknown, use the last known good template, mark the level fragile, and open an issue. |
| REQ-005-07 | If rotation fails, pin the healthy account, notify the user, and keep the failed account visible with its reason. |
| REQ-005-08 | If a probe cannot run offline, show the last known result with its timestamp and mark it stale. |
| REQ-005-09 | If the disclosure cannot be displayed (for example headless), refuse to enable the level. |
| REQ-005-10 | If the keychain is unavailable, refuse persistence and use session-only memory with a visible warning. |
| REQ-005-11 | If L3 is unavailable, use manual capture (L2). L6/L7 are removed (ADR-0026). |
| REQ-005-12 | If probes are disabled for privacy, show a 'manual' state and a test-now action. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

Owner decision at G0 (2026-12-01): all ladder levels are presented equally; the ToS status is shown, not used to hide or demote a level, and the plain-language disclosure (REQ-005-09) is mandatory before enabling any non-official level.

## 10. Out of scope

- Subscription pooling.
- Resale.
- Automated bypass of account bans.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).
- G2 decision (2026-12-01): rotation occurs only on hard quota exhaustion; transient 429s do not rotate. At least 2 accounts are required; the maximum is provisionally 5.
- A-049/ADR-0026: cookie/localStorage/storageState capture and browser web transport are removed permanently; L6/L7 no longer exist.

## 12. Open questions

- Decided at G0: v1 release-blocking providers are OpenAI, Anthropic, Gemini, Ollama, OpenRouter; Copilot is tolerated; Token Harbor pending decision #3. Accounts per provider remains open.
- Rotation policy resolved at G2 (2026-12-01): rotate only on hard quota exhaustion.
- Deferred to G3: Token Harbor is not on the v1 release list; use the custom-adapter escape hatch until its API is specified.

---
Traceability: REQ-005-01, REQ-005-02, REQ-005-03, REQ-005-04, REQ-005-05, REQ-005-06, REQ-005-07, REQ-005-08, REQ-005-09, REQ-005-10, REQ-005-11, REQ-005-12 -> AC-005-01, AC-005-02, AC-005-03, AC-005-04, AC-005-05, AC-005-06, AC-005-07, AC-005-08, AC-005-09, AC-005-10, AC-005-11, AC-005-12, AC-005-13, AC-005-14, AC-005-15, AC-005-16, AC-005-17. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
