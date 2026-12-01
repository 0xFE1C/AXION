# Tasks - Feature 020 - Packaging, updates, and telemetry

Status: **Draft (G4)**. Tasks are not executable until the gate before them is approved.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [ ] TASK-020-01 [P] Write failing acceptance tests for AC-020-01, AC-020-02, AC-020-03  (AC-020-01, AC-020-02, AC-020-03)
  - blocked by: none · verify: `cargo test --workspace` · status: pending-g4

## Phase B - Preferred implementation

- [ ] TASK-020-02 Implement preferred path for REQ-020-01, REQ-020-02  (REQ-020-01, REQ-020-02)
  - blocked by: TASK-020-01 · verify: `cargo test --workspace` · status: pending-g4

## Phase C - Fallback and degradation

- [ ] TASK-020-03 Implement fallback and degradation paths from spec section 8  (REQ-020-01, REQ-020-02)
  - blocked by: TASK-020-02 · verify: `cargo test --workspace` · status: pending-g4

## Phase D - Integration and UI

- [ ] TASK-020-04 Integrate UI/contracts and enforce permissions  (AC-020-01, AC-020-02, AC-020-03)
  - blocked by: TASK-020-02, TASK-020-03 · verify: `cargo test --workspace` · status: pending-g4

## Phase E - Hardening, docs, evidence

- [ ] TASK-020-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-020-01, AC-020-02, AC-020-03)
  - blocked by: TASK-020-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: pending-g4

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
