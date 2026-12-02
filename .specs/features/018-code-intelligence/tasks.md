# Tasks - Feature 018 - Code intelligence

Status: **DONE (M10 Verified · Closes GitHub Issue #2)** · Last updated: 2026-12-02
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-018-01 [P] Write failing acceptance tests for AC-018-01, AC-018-02, AC-018-03  (AC-018-01, AC-018-02, AC-018-03)
  - blocked by: none · verify: `cargo test -p axion-codegraph --test codegraph_m10_acceptance` · status: done

## Phase B - Preferred implementation

- [x] TASK-018-02 Implement preferred path for REQ-018-01, REQ-018-02  (REQ-018-01, REQ-018-02)
  - blocked by: TASK-018-01 · verify: `cargo test -p axion-codegraph` · status: done

## Phase C - Fallback and degradation

- [x] TASK-018-03 Implement fallback and degradation paths from spec section 8  (REQ-018-01, REQ-018-02)
  - blocked by: TASK-018-02 · verify: `cargo test -p axion-codegraph --test codegraph_m10_acceptance` · status: done

## Phase D - Integration and UI

- [x] TASK-018-04 Integrate UI/contracts and enforce permissions  (AC-018-01, AC-018-02, AC-018-03)
  - blocked by: TASK-018-02, TASK-018-03 · verify: `cargo test -p axion-app --test intelligence_voice_m10_e2e_ui` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-018-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-018-01, AC-018-02, AC-018-03)
  - blocked by: TASK-018-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
