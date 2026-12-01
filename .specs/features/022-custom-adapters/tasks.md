# Tasks - Feature 022 - Custom adapters

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-022-01 [P] Write failing acceptance tests for AC-022-01, AC-022-02, AC-022-03, AC-022-04  (AC-022-01, AC-022-02, AC-022-03, AC-022-04)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-022-02 Implement preferred path for REQ-022-01, REQ-022-02, REQ-022-03  (REQ-022-01, REQ-022-02, REQ-022-03)
  - blocked by: TASK-022-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-022-03 Implement fallback and degradation paths from spec section 8  (REQ-022-01, REQ-022-02, REQ-022-03)
  - blocked by: TASK-022-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-022-04 Integrate UI/contracts and enforce permissions  (AC-022-01, AC-022-02, AC-022-03, AC-022-04)
  - blocked by: TASK-022-02, TASK-022-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-022-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-022-01, AC-022-02, AC-022-03, AC-022-04)
  - blocked by: TASK-022-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
