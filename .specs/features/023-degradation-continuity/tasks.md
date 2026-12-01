# Tasks - Feature 023 - Degradation and continuity

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-023-01 [P] Write failing acceptance tests for AC-023-01, AC-023-02, AC-023-03, AC-023-04, AC-023-05  (AC-023-01, AC-023-02, AC-023-03, AC-023-04, AC-023-05)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-023-02 Implement preferred path for REQ-023-01, REQ-023-02, REQ-023-03, REQ-023-04  (REQ-023-01, REQ-023-02, REQ-023-03, REQ-023-04)
  - blocked by: TASK-023-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-023-03 Implement fallback and degradation paths from spec section 8  (REQ-023-01, REQ-023-02, REQ-023-03, REQ-023-04)
  - blocked by: TASK-023-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-023-04 Integrate UI/contracts and enforce permissions  (AC-023-01, AC-023-02, AC-023-03, AC-023-04, AC-023-05)
  - blocked by: TASK-023-02, TASK-023-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-023-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-023-01, AC-023-02, AC-023-03, AC-023-04, AC-023-05)
  - blocked by: TASK-023-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
