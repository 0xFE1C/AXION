# Tasks - Feature 018 - Code intelligence

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-018-01 [P] Write failing acceptance tests for AC-018-01, AC-018-02, AC-018-03  (AC-018-01, AC-018-02, AC-018-03)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-018-02 Implement preferred path for REQ-018-01, REQ-018-02  (REQ-018-01, REQ-018-02)
  - blocked by: TASK-018-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-018-03 Implement fallback and degradation paths from spec section 8  (REQ-018-01, REQ-018-02)
  - blocked by: TASK-018-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-018-04 Integrate UI/contracts and enforce permissions  (AC-018-01, AC-018-02, AC-018-03)
  - blocked by: TASK-018-02, TASK-018-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-018-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-018-01, AC-018-02, AC-018-03)
  - blocked by: TASK-018-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
