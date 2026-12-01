# Tasks - Feature 009 - Session workspace UI

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-009-01 [P] Write failing acceptance tests for AC-009-01, AC-009-02, AC-009-03, AC-009-04, AC-009-05  (AC-009-01, AC-009-02, AC-009-03, AC-009-04, AC-009-05)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-009-02 Implement preferred path for REQ-009-01, REQ-009-02, REQ-009-03  (REQ-009-01, REQ-009-02, REQ-009-03)
  - blocked by: TASK-009-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-009-03 Implement fallback and degradation paths from spec section 8  (REQ-009-01, REQ-009-02, REQ-009-03)
  - blocked by: TASK-009-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-009-04 Integrate UI/contracts and enforce permissions  (AC-009-01, AC-009-02, AC-009-03, AC-009-04, AC-009-05)
  - blocked by: TASK-009-02, TASK-009-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-009-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-009-01, AC-009-02, AC-009-03, AC-009-04, AC-009-05)
  - blocked by: TASK-009-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
