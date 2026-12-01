# Tasks - Feature 006 - Agent runtime

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-006-01 [P] Write failing acceptance tests for AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06  (AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-006-02 Implement preferred path for REQ-006-01, REQ-006-02, REQ-006-03, REQ-006-04, REQ-006-05  (REQ-006-01, REQ-006-02, REQ-006-03, REQ-006-04, REQ-006-05)
  - blocked by: TASK-006-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-006-03 Implement fallback and degradation paths from spec section 8  (REQ-006-01, REQ-006-02, REQ-006-03, REQ-006-04, REQ-006-05)
  - blocked by: TASK-006-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-006-04 Integrate UI/contracts and enforce permissions  (AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06)
  - blocked by: TASK-006-02, TASK-006-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-006-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06)
  - blocked by: TASK-006-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
