# Tasks - Feature 021 - Connectivity shim

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-021-01 [P] Write failing acceptance tests for AC-021-01, AC-021-02, AC-021-03, AC-021-04, AC-021-05, AC-021-06  (AC-021-01, AC-021-02, AC-021-03, AC-021-04, AC-021-05, AC-021-06)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-021-02 Implement preferred path for REQ-021-01, REQ-021-02, REQ-021-03, REQ-021-04  (REQ-021-01, REQ-021-02, REQ-021-03, REQ-021-04)
  - blocked by: TASK-021-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-021-03 Implement fallback and degradation paths from spec section 8  (REQ-021-01, REQ-021-02, REQ-021-03, REQ-021-04)
  - blocked by: TASK-021-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-021-04 Integrate UI/contracts and enforce permissions  (AC-021-01, AC-021-02, AC-021-03, AC-021-04, AC-021-05, AC-021-06)
  - blocked by: TASK-021-02, TASK-021-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-021-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-021-01, AC-021-02, AC-021-03, AC-021-04, AC-021-05, AC-021-06)
  - blocked by: TASK-021-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
