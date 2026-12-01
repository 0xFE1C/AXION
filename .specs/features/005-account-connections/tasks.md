# Tasks - Feature 005 - Account connections and subscription modes

Status: **Complete (M3)** · Verified: 2026-12-01 (17/17 acceptance tests green via local loopback/fixtures; live S-09 vendor checks remain gated on owner credentials)
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-005-01 [P] Write failing acceptance tests for AC-005-01, AC-005-02, AC-005-03, AC-005-04, AC-005-05, AC-005-06, AC-005-07, AC-005-08, AC-005-09, AC-005-10, AC-005-11, AC-005-12, AC-005-13, AC-005-14, AC-005-15, AC-005-16, AC-005-17  (AC-005-01, AC-005-02, AC-005-03, AC-005-04, AC-005-05, AC-005-06, AC-005-07, AC-005-08, AC-005-09, AC-005-10, AC-005-11, AC-005-12, AC-005-13, AC-005-14, AC-005-15, AC-005-16, AC-005-17)
  - blocked by: none · verify: `cargo test -p axion-providers --test account_connections_acceptance` · status: done

## Phase B - Preferred implementation

- [x] TASK-005-02 Implement preferred path for REQ-005-01, REQ-005-02, REQ-005-03, REQ-005-04, REQ-005-05, REQ-005-06, REQ-005-07, REQ-005-08, REQ-005-09, REQ-005-10, REQ-005-11, REQ-005-12  (REQ-005-01, REQ-005-02, REQ-005-03, REQ-005-04, REQ-005-05, REQ-005-06, REQ-005-07, REQ-005-08, REQ-005-09, REQ-005-10, REQ-005-11, REQ-005-12)
  - blocked by: TASK-005-01 · verify: `cargo test -p axion-providers --test account_connections_acceptance` · status: done

## Phase C - Fallback and degradation

- [x] TASK-005-03 Implement fallback and degradation paths from spec section 8  (REQ-005-01, REQ-005-02, REQ-005-03, REQ-005-04, REQ-005-05, REQ-005-06, REQ-005-07, REQ-005-08, REQ-005-09, REQ-005-10, REQ-005-11, REQ-005-12)
  - blocked by: TASK-005-02 · verify: `cargo test -p axion-providers --test account_connections_acceptance` · status: done

## Phase D - Integration and UI

- [x] TASK-005-04 Integrate UI/contracts and enforce permissions  (AC-005-01, AC-005-02, AC-005-03, AC-005-04, AC-005-05, AC-005-06, AC-005-07, AC-005-08, AC-005-09, AC-005-10, AC-005-11, AC-005-12, AC-005-13, AC-005-14, AC-005-15, AC-005-16, AC-005-17)
  - blocked by: TASK-005-02, TASK-005-03 · verify: `cargo test -p axion-providers --test account_connections_acceptance` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-005-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-005-01, AC-005-02, AC-005-03, AC-005-04, AC-005-05, AC-005-06, AC-005-07, AC-005-08, AC-005-09, AC-005-10, AC-005-11, AC-005-12, AC-005-13, AC-005-14, AC-005-15, AC-005-16, AC-005-17)
  - blocked by: TASK-005-04 · verify: `cargo fmt --check && cargo clippy -p axion-providers --all-targets -- -D warnings && cargo test -p axion-providers --test account_connections_acceptance` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
