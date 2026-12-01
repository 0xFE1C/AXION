# Tasks - Feature 008 - Permissions, sandbox, and kill switch

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-008-01 [P] Write failing acceptance tests for AC-008-01, AC-008-02, AC-008-03, AC-008-04, AC-008-05, AC-008-06  (AC-008-01, AC-008-02, AC-008-03, AC-008-04, AC-008-05, AC-008-06)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-008-02 Implement preferred path for REQ-008-01, REQ-008-02, REQ-008-03, REQ-008-04  (REQ-008-01, REQ-008-02, REQ-008-03, REQ-008-04)
  - blocked by: TASK-008-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-008-03 Implement fallback and degradation paths from spec section 8  (REQ-008-01, REQ-008-02, REQ-008-03, REQ-008-04)
  - blocked by: TASK-008-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-008-04 Integrate UI/contracts and enforce permissions  (AC-008-01, AC-008-02, AC-008-03, AC-008-04, AC-008-05, AC-008-06)
  - blocked by: TASK-008-02, TASK-008-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-008-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-008-01, AC-008-02, AC-008-03, AC-008-04, AC-008-05, AC-008-06)
  - blocked by: TASK-008-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
