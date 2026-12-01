# Feature 017 - Scientific writing

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M9 · Depends on: 016 · Personas: P3
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Typst projects compile in-app with citations and figures; LaTeX uses a managed distribution chosen by ADR; when TeX cannot be installed, Typst is the shipped fallback.

## 2. Goals and non-goals

### Goals

- Typst compilation with live preview.
- Managed LaTeX distribution chosen by ADR.
- BibTeX/CSL citations, figures, linting, templates.
- Fallback to Typst with a conversion helper.

### Non-goals

- Journal submission automation.
- A full TeX IDE.

## 3. User stories

- As a researcher or student (P3), I want the following outcome: typst compilation with live preview.
- As a researcher or student (P3), I want the following outcome: managed LaTeX distribution chosen by ADR.
- As a researcher or student (P3), I want the following outcome: bibTeX/CSL citations, figures, linting, templates.
- As a researcher or student (P3), I want the following outcome: fallback to Typst with a conversion helper.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-017-01 | Typst projects shall compile in-app; LaTeX shall use a managed distribution chosen by ADR, with live preview, BibTeX and CSL citations, figure generation, reference linting, and submission templates. | MUST | seed §4.4 |
| REQ-017-02 | When a TeX distribution cannot be installed, the system shall fall back to the Typst path with a conversion helper. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-017-01 | Given a Typst or LaTeX project, when compiled, then a preview builds, citations resolve, figures render, linting reports issues, and templates compile. | REQ-017-01 | compiled paper demo |
| AC-017-02 | Given a missing TeX distribution, when the user compiles, then Typst is offered with a conversion helper and the loss is documented. | REQ-017-02 | compiled paper demo |
| AC-017-03 | Given a paper with 50 citations, when compiled, then all citations resolve and the bibliography matches CSL. | REQ-017-01 | citation fixture |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-017-01 | Compile feedback is incremental. | Measured per test strategy and the feature plan |
| NFR-017-02 | Citation errors are actionable. | Measured per test strategy and the feature plan |
| NFR-017-03 | Templates are reproducible. | Measured per test strategy and the feature plan |
| NFR-017-04 | No network is required after setup. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Missing fonts.
- Large bibliography.
- Shell-escape disabled.
- TeX install blocked.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-017-01 | If the LaTeX distribution cannot be installed, fall back to the Typst path with a conversion helper. |
| REQ-017-02 | If conversion loses constructs, keep the original source side by side and report the loss. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Journal submission automation.
- Full TeX IDE.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: LaTeX strategy (ADR-0015).]
- [NEEDS CLARIFICATION: Bundled Typst/Tectonic licensing.]

---
Traceability: REQ-017-01, REQ-017-02 -> AC-017-01, AC-017-02, AC-017-03. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
