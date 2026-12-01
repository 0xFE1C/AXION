# ADR-0014 — Document Engines

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

No single Rust crate edits XLSX in place; PPTX has no mature Rust writer; PDF forms need pdfium; licensing varies.

## Options considered

- A: one bundled office suite (rejected: size/licensing).
- B: native crates for creation/read + isolated LibreOffice for recalc/render + template path for PPTX (adopted).
- C: pure Rust only (rejected: cannot meet PPTX/form fidelity).

## Decision

Adopt B. XLSX: rust_xlsxwriter for new workbooks, calamine for reads, IronCalc as in-process recalc fallback after license confirmation, LibreOffice headless as an isolated recalculator/renderer. DOCX: docx-rs. PDF: lopdf for structure, pdfium-render for forms/extraction with a per-OS pdfium binary. PPTX: template-clone + render/fidelity gate first; a bundled tool requires a follow-up ADR. Pandoc is CLI-only (GPL), never linked. Every output goes through round-trip fixtures.

## Fallback if the decision fails

If an engine cannot preserve content, deliver a read-only preview plus a conversion path and label the fidelity loss; keep the source.

## Consequences

Positive: real files, bounded licensing. Negative: pdfium packaging and LibreOffice process management. Follow-ups: fixtures at M9; paper ADR-0015.

## References

- R11 (documents)
- REQ-016-01..02
- seed 4.4 REQ-016

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
