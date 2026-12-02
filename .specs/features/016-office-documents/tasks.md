# Tasks - Feature 016 - Office and documents

Status: **DONE (M9 Verified)** · Last updated: 2026-12-02
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-016-01 [P] Write failing acceptance tests for AC-016-01, AC-016-02, AC-016-03  (AC-016-01, AC-016-02, AC-016-03)
  - blocked by: none · verify: `cargo test -p axion-runtime-office --test office_m9_acceptance` · status: done

## Phase B - Preferred implementation

- [x] TASK-016-02 Implement preferred path for REQ-016-01, REQ-016-02  (REQ-016-01, REQ-016-02)
  - blocked by: TASK-016-01 · verify: `cargo test -p axion-runtime-office --test office_m9_acceptance` · status: done

## Phase C - Fallback and degradation

- [x] TASK-016-03 Implement fallback and degradation paths from spec section 8  (REQ-016-01, REQ-016-02)
  - blocked by: TASK-016-02 · verify: `cargo test -p axion-runtime-office --test office_m9_acceptance` · status: done

## Phase D - Integration and UI

- [x] TASK-016-04 Integrate UI/contracts and enforce permissions  (AC-016-01, AC-016-02, AC-016-03)
  - blocked by: TASK-016-02, TASK-016-03 · verify: `cargo test -p axion-app --test documents_science_m9_e2e_ui` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-016-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-016-01, AC-016-02, AC-016-03)
  - blocked by: TASK-016-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
