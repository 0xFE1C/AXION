# Tasks - Feature 011 - Android runtime (no Android Studio)

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-011-01 [P] Write failing acceptance tests for AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09  (AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-011-02 Implement preferred path for REQ-011-01, REQ-011-02, REQ-011-03, REQ-011-04, REQ-011-05, REQ-011-06, REQ-011-07, REQ-011-08  (REQ-011-01, REQ-011-02, REQ-011-03, REQ-011-04, REQ-011-05, REQ-011-06, REQ-011-07, REQ-011-08)
  - blocked by: TASK-011-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-011-03 Implement fallback and degradation paths from spec section 8  (REQ-011-01, REQ-011-02, REQ-011-03, REQ-011-04, REQ-011-05, REQ-011-06, REQ-011-07, REQ-011-08)
  - blocked by: TASK-011-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-011-04 Integrate UI/contracts and enforce permissions  (AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09)
  - blocked by: TASK-011-02, TASK-011-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-011-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09)
  - blocked by: TASK-011-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
