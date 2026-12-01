# Tasks - Feature 014 - Agent teams

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-014-01 [P] Write failing acceptance tests for AC-014-01, AC-014-02, AC-014-03, AC-014-04  (AC-014-01, AC-014-02, AC-014-03, AC-014-04)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-014-02 Implement preferred path for REQ-014-01, REQ-014-02, REQ-014-03  (REQ-014-01, REQ-014-02, REQ-014-03)
  - blocked by: TASK-014-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-014-03 Implement fallback and degradation paths from spec section 8  (REQ-014-01, REQ-014-02, REQ-014-03)
  - blocked by: TASK-014-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-014-04 Integrate UI/contracts and enforce permissions  (AC-014-01, AC-014-02, AC-014-03, AC-014-04)
  - blocked by: TASK-014-02, TASK-014-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-014-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-014-01, AC-014-02, AC-014-03, AC-014-04)
  - blocked by: TASK-014-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
