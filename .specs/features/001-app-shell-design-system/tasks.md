# Tasks - Feature 001 - App shell and design system

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-001-01 [P] Write failing acceptance tests for AC-001-01, AC-001-02, AC-001-03, AC-001-04, AC-001-05, AC-001-06, AC-001-07, AC-001-08  (AC-001-01, AC-001-02, AC-001-03, AC-001-04, AC-001-05, AC-001-06, AC-001-07, AC-001-08)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-001-02 Implement preferred path for REQ-001-01, REQ-001-02, REQ-001-03, REQ-001-04, REQ-001-05  (REQ-001-01, REQ-001-02, REQ-001-03, REQ-001-04, REQ-001-05)
  - blocked by: TASK-001-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-001-03 Implement fallback and degradation paths from spec section 8  (REQ-001-01, REQ-001-02, REQ-001-03, REQ-001-04, REQ-001-05)
  - blocked by: TASK-001-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-001-04 Integrate UI/contracts and enforce permissions  (AC-001-01, AC-001-02, AC-001-03, AC-001-04, AC-001-05, AC-001-06, AC-001-07, AC-001-08)
  - blocked by: TASK-001-02, TASK-001-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-001-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-001-01, AC-001-02, AC-001-03, AC-001-04, AC-001-05, AC-001-06, AC-001-07, AC-001-08)
  - blocked by: TASK-001-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
