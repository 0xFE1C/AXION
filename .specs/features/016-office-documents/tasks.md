# Tasks - Feature 016 - Office and documents

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-016-01 [P] Write failing acceptance tests for AC-016-01, AC-016-02, AC-016-03  (AC-016-01, AC-016-02, AC-016-03)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-016-02 Implement preferred path for REQ-016-01, REQ-016-02  (REQ-016-01, REQ-016-02)
  - blocked by: TASK-016-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-016-03 Implement fallback and degradation paths from spec section 8  (REQ-016-01, REQ-016-02)
  - blocked by: TASK-016-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-016-04 Integrate UI/contracts and enforce permissions  (AC-016-01, AC-016-02, AC-016-03)
  - blocked by: TASK-016-02, TASK-016-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-016-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-016-01, AC-016-02, AC-016-03)
  - blocked by: TASK-016-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
