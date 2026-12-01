# Tasks - Feature 006 - Agent runtime

Status: **Complete (M2)** · Verified: 2026-12-01
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-006-01 [P] Write acceptance tests for AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06  (AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06)
  - blocked by: none · verify: `cargo test --workspace` · status: done

## Phase B - Preferred implementation

- [x] TASK-006-02 Implement preferred path for REQ-006-01, REQ-006-02, REQ-006-03, REQ-006-04, REQ-006-05  (REQ-006-01, REQ-006-02, REQ-006-03, REQ-006-04, REQ-006-05)
  - blocked by: TASK-006-01 · verify: `cargo test --workspace` · status: done

## Phase C - Fallback and degradation

- [x] TASK-006-03 Implement fallback and degradation paths from spec section 8  (REQ-006-01, REQ-006-02, REQ-006-03, REQ-006-04, REQ-006-05)
  - blocked by: TASK-006-02 · verify: `cargo test --workspace` · status: done

## Phase D - Integration and UI

- [x] TASK-006-04 Integrate UI/contracts and enforce permissions  (AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06)
  - blocked by: TASK-006-02, TASK-006-03 · verify: `cargo test --workspace` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-006-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-006-01, AC-006-02, AC-006-03, AC-006-04, AC-006-05, AC-006-06)
  - blocked by: TASK-006-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
