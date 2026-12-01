# Tasks - Feature 010 - Embedded browser and web testing

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-010-01 [P] Write failing acceptance tests for AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09  (AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-010-02 Implement preferred path for REQ-010-01, REQ-010-02, REQ-010-03, REQ-010-04, REQ-010-05, REQ-010-06, REQ-010-07, REQ-010-08  (REQ-010-01, REQ-010-02, REQ-010-03, REQ-010-04, REQ-010-05, REQ-010-06, REQ-010-07, REQ-010-08)
  - blocked by: TASK-010-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-010-03 Implement fallback and degradation paths from spec section 8  (REQ-010-01, REQ-010-02, REQ-010-03, REQ-010-04, REQ-010-05, REQ-010-06, REQ-010-07, REQ-010-08)
  - blocked by: TASK-010-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-010-04 Integrate UI/contracts and enforce permissions  (AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09)
  - blocked by: TASK-010-02, TASK-010-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-010-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09)
  - blocked by: TASK-010-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
