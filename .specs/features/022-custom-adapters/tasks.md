# Tasks - Feature 022 - Custom adapters

Status: **Complete (M3)** · Verified: 2026-12-01
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-022-01 [P] Write acceptance tests for AC-022-01, AC-022-02, AC-022-03, AC-022-04  (AC-022-01, AC-022-02, AC-022-03, AC-022-04)
  - blocked by: none · verify: `cargo test -p axion-providers --test custom_adapters_acceptance` · status: done

## Phase B - Preferred implementation

- [x] TASK-022-02 Implement preferred path for REQ-022-01, REQ-022-02, REQ-022-03  (REQ-022-01, REQ-022-02, REQ-022-03)
  - blocked by: TASK-022-01 · verify: `cargo test -p axion-providers --test custom_adapters_acceptance` · status: done

## Phase C - Fallback and degradation

- [x] TASK-022-03 Implement fallback and degradation paths from spec section 8  (REQ-022-01, REQ-022-02, REQ-022-03)
  - blocked by: TASK-022-02 · verify: `cargo test -p axion-providers --test custom_adapters_acceptance` · status: done

## Phase D - Integration and UI

- [x] TASK-022-04 Integrate UI/contracts and enforce permissions  (AC-022-01, AC-022-02, AC-022-03, AC-022-04)
  - blocked by: TASK-022-02, TASK-022-03 · verify: `cargo test -p axion-providers --test custom_adapters_acceptance` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-022-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-022-01, AC-022-02, AC-022-03, AC-022-04)
  - blocked by: TASK-022-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
