# Tasks - Feature 002 - Onboarding and settings

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-002-01 [P] Write failing acceptance tests for AC-002-01, AC-002-02, AC-002-03, AC-002-04, AC-002-05, AC-002-06  (AC-002-01, AC-002-02, AC-002-03, AC-002-04, AC-002-05, AC-002-06)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-002-02 Implement preferred path for REQ-002-01, REQ-002-02, REQ-002-03, REQ-002-04, REQ-002-05  (REQ-002-01, REQ-002-02, REQ-002-03, REQ-002-04, REQ-002-05)
  - blocked by: TASK-002-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-002-03 Implement fallback and degradation paths from spec section 8  (REQ-002-01, REQ-002-02, REQ-002-03, REQ-002-04, REQ-002-05)
  - blocked by: TASK-002-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-002-04 Integrate UI/contracts and enforce permissions  (AC-002-01, AC-002-02, AC-002-03, AC-002-04, AC-002-05, AC-002-06)
  - blocked by: TASK-002-02, TASK-002-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-002-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-002-01, AC-002-02, AC-002-03, AC-002-04, AC-002-05, AC-002-06)
  - blocked by: TASK-002-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
