# Tasks - Feature 012 - iOS runtime

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-012-01 [P] Write failing acceptance tests for AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06  (AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-012-02 Implement preferred path for REQ-012-01, REQ-012-02, REQ-012-03, REQ-012-04, REQ-012-05  (REQ-012-01, REQ-012-02, REQ-012-03, REQ-012-04, REQ-012-05)
  - blocked by: TASK-012-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-012-03 Implement fallback and degradation paths from spec section 8  (REQ-012-01, REQ-012-02, REQ-012-03, REQ-012-04, REQ-012-05)
  - blocked by: TASK-012-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-012-04 Integrate UI/contracts and enforce permissions  (AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06)
  - blocked by: TASK-012-02, TASK-012-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-012-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06)
  - blocked by: TASK-012-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
