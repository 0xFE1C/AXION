# Tasks - Feature 004 - Provider gateway

Status: **DONE (M1, 2026-12-01)**
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-004-01 [P] Write acceptance tests for AC-004-01..AC-004-10  (AC-004-01, AC-004-02, AC-004-03, AC-004-04, AC-004-05, AC-004-06, AC-004-07, AC-004-08, AC-004-09, AC-004-10)
  - blocked by: none · verify: `cargo test -p axion-providers` · status: done

## Phase B - Preferred implementation

- [x] TASK-004-02 Implement preferred path for REQ-004-01..REQ-004-06  (REQ-004-01, REQ-004-02, REQ-004-03, REQ-004-04, REQ-004-05, REQ-004-06)
  - blocked by: TASK-004-01 · verify: `cargo test -p axion-providers` · status: done

## Phase C - Fallback and degradation

- [x] TASK-004-03 Implement fallback and degradation paths from spec section 8  (REQ-004-01, REQ-004-02, REQ-004-03, REQ-004-04, REQ-004-05, REQ-004-06)
  - blocked by: TASK-004-02 · verify: `cargo test -p axion-providers` · status: done

## Phase D - Integration and UI

- [x] TASK-004-04 Integrate gateway capability guards, retry/fallback, and ModelChipView projections  (AC-004-01, AC-004-02, AC-004-03, AC-004-04, AC-004-05, AC-004-06, AC-004-07, AC-004-08, AC-004-09, AC-004-10)
  - blocked by: TASK-004-02, TASK-004-03 · verify: `cargo test -p axion-providers` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-004-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-004-01, AC-004-02, AC-004-03, AC-004-04, AC-004-05, AC-004-06, AC-004-07, AC-004-08, AC-004-09, AC-004-10)
  - blocked by: TASK-004-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test -p axion-providers` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
