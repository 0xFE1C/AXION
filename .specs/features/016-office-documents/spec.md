# Feature 016 - Office and documents

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M9 · Depends on: 007, 008 · Personas: P2, P3
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

AXION creates and edits real office files with preview and round-trip checks, preserving unmodified content and preferring native Rust engines.

## 2. Goals and non-goals

### Goals

- Create/edit XLSX (formulas, charts), PPTX, DOCX, PDF (fill/merge/extract, optional OCR).
- In-app preview and preservation of unmodified content.
- Round-trip tests against reference libraries.
- Native Rust preferred; bundled tools need an ADR.

### Non-goals

- Real-time collaborative editing.
- Full Office UI parity.

## 3. User stories

- As a knowledge worker (P2), I want the following outcome: create/edit XLSX (formulas, charts), PPTX, DOCX, PDF (fill/merge/extract, optional OCR).
- As a researcher or student (P3), I want the following outcome: in-app preview and preservation of unmodified content.
- As a knowledge worker (P2), I want the following outcome: round-trip tests against reference libraries.
- As a researcher or student (P3), I want the following outcome: native Rust preferred; bundled tools need an ADR.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-016-01 | The agent shall create and edit XLSX (formulas, charts), PPTX, DOCX, and PDF (fill, merge, extract, optional OCR), with in-app preview and preservation of unmodified content. | MUST | seed §4.4 |
| REQ-016-02 | Output shall pass round-trip tests with reference libraries; native Rust libraries are preferred and bundled tools require an ADR. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-016-01 | Given a source document, when the agent edits one part, then the change is visible in preview and unmodified parts are byte-stable or semantically unchanged. | REQ-016-01 | round-trip fidelity fixtures |
| AC-016-02 | Given generated files, when round-tripped with reference libraries, then the fixture suite passes; any bundled tool has an accepted ADR. | REQ-016-02 | round-trip fidelity fixtures |
| AC-016-03 | Given a template with styles and charts, when edited and reopened, then unmodified elements and styles are preserved. | REQ-016-01, REQ-016-02 | template round-trip |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-016-01 | No silent content loss. | Measured per test strategy and the feature plan |
| NFR-016-02 | Preview matches the saved file. | Measured per test strategy and the feature plan |
| NFR-016-03 | Memory is bounded for large files. | Measured per test strategy and the feature plan |
| NFR-016-04 | Bundled-tool licenses are recorded. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Macros.
- External links.
- Missing fonts.
- Huge spreadsheets.
- Encrypted PDFs.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-016-01 | If an engine cannot preserve a feature, ship a read-only preview plus a conversion path and label the fidelity loss. |
| REQ-016-02 | If round-trip fails, keep the source, deliver the best-effort output, and file an issue with the failing fixture. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Collaborative editing.
- Macro execution.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Document engines (ADR-0014). PPTX has no mature Rust writer (R11); decide template-clone + render gate vs bundled LibreOffice at G3.]
- [NEEDS CLARIFICATION: Bundled tools licensing (LibreOffice/Pandoc).]

---
Traceability: REQ-016-01, REQ-016-02 -> AC-016-01, AC-016-02, AC-016-03. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
