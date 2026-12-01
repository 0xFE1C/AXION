# Feature 007 - Tool registry, MCP, and ACP

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M3 · Depends on: 006, 008 · Personas: P1, P4
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Every capability the model can call is a declared tool. Built-in tools, MCP servers, and external ACP agents share one registry with permissions and isolation.

## 2. Goals and non-goals

### Goals

- Every tool declares schema, permission class, timeout, and output limit.
- Built-in tools cover files, search, shell, git, HTTP, browser, devices, documents, and skills.
- MCP client supports stdio and streamable HTTP with per-tool overrides.
- ACP hosts external agents without letting one failure crash AXION.

### Non-goals

- Executing arbitrary untrusted plugins outside the skills/extension model.
- A public tool marketplace.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: every tool declares schema, permission class, timeout, and output limit.
- As a automator or power user (P4), I want the following outcome: built-in tools cover files, search, shell, git, HTTP, browser, devices, documents, and skills.
- As a solo full-stack or mobile developer (P1), I want the following outcome: mCP client supports stdio and streamable HTTP with per-tool overrides.
- As a automator or power user (P4), I want the following outcome: aCP hosts external agents without letting one failure crash AXION.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-007-01 | Each tool shall declare name, JSON schema, permission class, timeout, and output limit. | MUST | seed §4.4 |
| REQ-007-02 | Built-in tools shall include filesystem, search, shell, git, HTTP fetch, browser, Android, iOS, document, and skill tools. | MUST | seed §4.4 |
| REQ-007-03 | The system shall act as an MCP client (stdio and streamable HTTP) with per-server and per-tool enable and permission overrides. | MUST | seed §4.4 |
| REQ-007-04 | The system shall act as an ACP client to host external agents; whether AXION also exposes its browser and emulator tools as an MCP server shall be decided by ADR. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-007-01 | Given a tool registration, when validated, then all five declarations exist and an invalid schema is rejected with a clear error. | REQ-007-01 | tool schema + MCP integration tests |
| AC-007-02 | Given the registry, when listed, then every built-in tool family is present with its permission class. | REQ-007-02 | tool schema + MCP integration tests |
| AC-007-03 | Given an MCP server, when configured, then it connects over the selected transport and per-server/per-tool overrides apply. | REQ-007-03 | tool schema + MCP integration tests |
| AC-007-04 | Given an external ACP agent, when hosted, then sessions run with permissions and cancellation; the MCP-server decision is recorded in ADR-0008. | REQ-007-04 | tool schema + MCP integration tests |
| AC-007-05 | Given a malicious tool schema, when registered, then it is rejected without crashing the registry. | REQ-007-01 | schema fuzz test |
| AC-007-06 | Given one failing MCP server and one healthy tool, when the agent runs, then the healthy tool remains usable. | REQ-007-03 | failure isolation test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-007-01 | Tool registration is <10 ms. | Measured per test strategy and the feature plan |
| NFR-007-02 | Output truncation is deterministic and labeled. | Measured per test strategy and the feature plan |
| NFR-007-03 | A faulty extension cannot crash the app. | Measured per test strategy and the feature plan |
| NFR-007-04 | Untrusted tool output is never treated as instructions. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Hung MCP server.
- Partial tool output.
- Malicious schema.
- Transport interruption.
- Tool name collision.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-007-01 | If a tool cannot declare a safe timeout or output limit, refuse registration and mark the tool unavailable. |
| REQ-007-02 | If a platform tool is unavailable, expose its documented fallback and a reason string instead of hiding it. |
| REQ-007-03 | If a server fails, isolate the failure, keep other tools usable, and show diagnostics with a retry. |
| REQ-007-04 | If ACP is unavailable for a binary, use subprocess/stream-json and label the reduced capability. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Arbitrary plugin execution.
- Public marketplace.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: AXION as an MCP server (ADR-0008).]
- [NEEDS CLARIFICATION: ACP crate version pin.]

---
Traceability: REQ-007-01, REQ-007-02, REQ-007-03, REQ-007-04 -> AC-007-01, AC-007-02, AC-007-03, AC-007-04, AC-007-05, AC-007-06. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
