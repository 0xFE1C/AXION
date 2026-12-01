# Feature 018 - Code intelligence

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M10 · Depends on: 007 · Personas: P1, P4
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Tree-sitter parsing, managed LSP servers, a symbol index, and a code property graph let the agent answer structural questions about a repository within budget.

## 2. Goals and non-goals

### Goals

- Parse major languages and manage LSP servers with consent.
- Build a symbol index and CPG the agent can query.
- Incremental updates under one second per file.

### Non-goals

- A full IDE replacement.
- Debugger parity.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: parse major languages and manage LSP servers with consent.
- As a automator or power user (P4), I want the following outcome: build a symbol index and CPG the agent can query.
- As a solo full-stack or mobile developer (P1), I want the following outcome: incremental updates under one second per file.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-018-01 | The system shall parse major languages with tree-sitter, manage LSP servers (downloaded with consent), and build a symbol index and code property graph that the agent can query. | MUST | seed §4.4 |
| REQ-018-02 | Incremental updates shall complete under 1 s per file change; initial indexing targets are set in the plan for a 1M-line repository. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-018-01 | Given a repository, when indexing completes, then symbols and CPG queries return references, definitions, and call edges for supported languages. | REQ-018-01 | symbol/call-graph queries |
| AC-018-02 | Given a file change, when reindexing, then the update completes in under 1 s on reference hardware; a 1M-line repository meets the plan target. | REQ-018-02 | symbol/call-graph queries |
| AC-018-03 | Given a symbol query on a 1M-line repository, when run, then it returns within the plan budget. | REQ-018-01, REQ-018-02 | scale fixture |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-018-01 | Incremental update <1 s per file. | Measured per test strategy and the feature plan |
| NFR-018-02 | Initial index target defined for 1M lines. | Measured per test strategy and the feature plan |
| NFR-018-03 | LSP downloads require consent. | Measured per test strategy and the feature plan |
| NFR-018-04 | Index corruption is recoverable. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Generated files.
- Huge monorepo.
- LSP crash.
- Unsupported language.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-018-01 | If an LSP is unavailable, use tree-sitter symbols and label the reduced depth. |
| REQ-018-02 | If the budget is missed, background-index with progress and keep queries on the last complete index. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- IDE replacement.
- Debugger.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- Resolved at G2 (2026-12-01): bounded 3-layer CPG (contains/declares; calls/imports lexical + LSP fallback with unresolved markers; intraprocedural def-use). No interprocedural or taint analysis in v1.
- [NEEDS CLARIFICATION: ADR-0016.]

---
Traceability: REQ-018-01, REQ-018-02 -> AC-018-01, AC-018-02, AC-018-03. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
