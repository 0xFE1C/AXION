# Tasks - Feature 003 - Storage (redb)

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-003-01 [P] Write failing acceptance tests for AC-003-01, AC-003-02, AC-003-03, AC-003-04, AC-003-05, AC-003-06  (AC-003-01, AC-003-02, AC-003-03, AC-003-04, AC-003-05, AC-003-06)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-003-02 Implement preferred path for REQ-003-01, REQ-003-02, REQ-003-03, REQ-003-04, REQ-003-05  (REQ-003-01, REQ-003-02, REQ-003-03, REQ-003-04, REQ-003-05)
  - blocked by: TASK-003-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-003-03 Implement fallback and degradation paths from spec section 8  (REQ-003-01, REQ-003-02, REQ-003-03, REQ-003-04, REQ-003-05)
  - blocked by: TASK-003-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-003-04 Integrate UI/contracts and enforce permissions  (AC-003-01, AC-003-02, AC-003-03, AC-003-04, AC-003-05, AC-003-06)
  - blocked by: TASK-003-02, TASK-003-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-003-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-003-01, AC-003-02, AC-003-03, AC-003-04, AC-003-05, AC-003-06)
  - blocked by: TASK-003-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
