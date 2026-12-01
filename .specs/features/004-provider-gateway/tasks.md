# Tasks - Feature 004 - Provider gateway

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-004-01 [P] Write failing acceptance tests for AC-004-01, AC-004-02, AC-004-03, AC-004-04, AC-004-05, AC-004-06, AC-004-07, AC-004-08, AC-004-09, AC-004-10  (AC-004-01, AC-004-02, AC-004-03, AC-004-04, AC-004-05, AC-004-06, AC-004-07, AC-004-08, AC-004-09, AC-004-10)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-004-02 Implement preferred path for REQ-004-01, REQ-004-02, REQ-004-03, REQ-004-04, REQ-004-05, REQ-004-06  (REQ-004-01, REQ-004-02, REQ-004-03, REQ-004-04, REQ-004-05, REQ-004-06)
  - blocked by: TASK-004-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-004-03 Implement fallback and degradation paths from spec section 8  (REQ-004-01, REQ-004-02, REQ-004-03, REQ-004-04, REQ-004-05, REQ-004-06)
  - blocked by: TASK-004-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-004-04 Integrate UI/contracts and enforce permissions  (AC-004-01, AC-004-02, AC-004-03, AC-004-04, AC-004-05, AC-004-06, AC-004-07, AC-004-08, AC-004-09, AC-004-10)
  - blocked by: TASK-004-02, TASK-004-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-004-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-004-01, AC-004-02, AC-004-03, AC-004-04, AC-004-05, AC-004-06, AC-004-07, AC-004-08, AC-004-09, AC-004-10)
  - blocked by: TASK-004-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
