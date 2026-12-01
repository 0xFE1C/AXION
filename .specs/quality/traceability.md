# Traceability

Status: Draft placeholder (Phase 4) · Seed §2.3

## Identifiers

`REQ-<feature>-<nn>` (functional), `NFR-<feature>-<nn>` (non-functional), `AC-<feature>-<nn>`
(acceptance criterion), `ADR-<nnnn>`, `TASK-<feature>-<nn>`, `RISK-<nn>`.

## Rules

- Every requirement has at least one acceptance criterion.
- Every task lists the REQ and AC it satisfies.
- Every test names the AC it verifies.
- `xtask traceability` regenerates this file and CI fails on:
  - an orphan requirement (no AC, no task),
  - an untested acceptance criterion,
  - a task with no requirement.

## Current state (2026-12-01)

No feature specs or tasks exist yet (Phase 1–4). The legacy `scripts/validate_sdd.py` targets a
removed `.agent/specs` tree and is not the replacement (assumption A-004). `xtask` is an M0
deliverable; until it exists, traceability is manual and not a CI gate.
