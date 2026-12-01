# Tasks - Feature 007 - Tool registry, MCP, and ACP

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-007-01 [P] Write failing acceptance tests for AC-007-01, AC-007-02, AC-007-03, AC-007-04, AC-007-05, AC-007-06  (AC-007-01, AC-007-02, AC-007-03, AC-007-04, AC-007-05, AC-007-06)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-007-02 Implement preferred path for REQ-007-01, REQ-007-02, REQ-007-03, REQ-007-04  (REQ-007-01, REQ-007-02, REQ-007-03, REQ-007-04)
  - blocked by: TASK-007-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-007-03 Implement fallback and degradation paths from spec section 8  (REQ-007-01, REQ-007-02, REQ-007-03, REQ-007-04)
  - blocked by: TASK-007-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-007-04 Integrate UI/contracts and enforce permissions  (AC-007-01, AC-007-02, AC-007-03, AC-007-04, AC-007-05, AC-007-06)
  - blocked by: TASK-007-02, TASK-007-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-007-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-007-01, AC-007-02, AC-007-03, AC-007-04, AC-007-05, AC-007-06)
  - blocked by: TASK-007-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
