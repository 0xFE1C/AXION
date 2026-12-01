# ADR-0016 — Code Intelligence Stack

Status: **Accepted (G2 owner decision)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

The indexer over-approximates call edges by bare name and never deletes stale edges; CPG scope must be bounded to stay correct.

## Options considered

- A: full CPG with interprocedural/taint (rejected: cost and false confidence).
- B: tree-sitter + LSP + bounded 3-layer CPG (adopted).
- C: symbol index only (rejected: insufficient for call-graph queries).

## Decision

Adopt B. tree-sitter parses major languages; LSP over stdio supplies definitions/references; the CPG has three edge layers: contains/declares, calls/imports resolved lexically first with LSP fallback and explicit `calls_unresolved`, and intraprocedural def-use. No interprocedural data flow, points-to, alias, or taint analysis in v1. Fix the bare-name broadcast and stale-edge defects, add a revision column, and index incrementally by changed files.

## Fallback if the decision fails

If an LSP is unavailable, use tree-sitter symbols and label the reduced depth; if the budget is missed, background-index with progress.

## Consequences

Positive: correct, explainable queries. Negative: limited depth. Follow-ups: scale fixtures; ADR-0016 follow-up at M10.

## References

- R12 (code intelligence)
- REQ-018-01..02
- G2 A-035

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
