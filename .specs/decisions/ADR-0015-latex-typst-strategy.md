# ADR-0015 — LaTeX Strategy and Typst Fallback

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Scientific writing needs citations, figures, and reproducible builds; Tectonic downloads support files; Pandoc is GPL; Typst is Apache-2.0 and embeddable.

## Options considered

- A: TeX Live only (rejected: heavy, platform variance).
- B: Typst in-process primary; Tectonic pinned bundle or system TeX for LaTeX; conversion helper (adopted).
- C: Pandoc as a linked dependency (rejected: GPL and process boundary).

## Decision

Adopt B. Typst 0.15 compiles in-process with hayagriva/citationberg for BibLaTeX/CSL, live preview, figure generation, and reference linting. LaTeX uses a managed Tectonic bundle pinned offline, or a user-provided TeX distribution; Tectonic's automatic downloads are disabled for reproducibility. A conversion helper maps projects to Typst when TeX is unavailable. Pandoc is CLI-only and never linked.

## Fallback if the decision fails

If TeX cannot be installed, compile with Typst and document conversion loss; if Typst lacks a construct, keep the original source side by side and report it.

## Consequences

Positive: offline, reproducible papers. Negative: conversion fidelity. Follow-ups: citation fixtures; template pack at M9.

## References

- R11 (Typst/Tectonic/Pandoc)
- REQ-017-01..02

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
