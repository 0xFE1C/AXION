# Tasks - Feature 015 - Automations

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-015-01 [P] Write failing acceptance tests for AC-015-01, AC-015-02, AC-015-03  (AC-015-01, AC-015-02, AC-015-03)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-015-02 Implement preferred path for REQ-015-01, REQ-015-02  (REQ-015-01, REQ-015-02)
  - blocked by: TASK-015-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-015-03 Implement fallback and degradation paths from spec section 8  (REQ-015-01, REQ-015-02)
  - blocked by: TASK-015-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-015-04 Integrate UI/contracts and enforce permissions  (AC-015-01, AC-015-02, AC-015-03)
  - blocked by: TASK-015-02, TASK-015-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-015-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-015-01, AC-015-02, AC-015-03)
  - blocked by: TASK-015-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
