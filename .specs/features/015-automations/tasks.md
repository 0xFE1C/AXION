# Tasks - Feature 015 - Automations

Status: **DONE (M8 — verified 2026-12-02)**.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-015-01 [P] Write acceptance tests for AC-015-01, AC-015-02, AC-015-03 (`crates/axion-services/tests/workflows_m8_acceptance.rs`)  (AC-015-01, AC-015-02, AC-015-03)
  - blocked by: none · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_015_` · status: done

## Phase B - Preferred implementation

- [x] TASK-015-02 Implement preferred path for REQ-015-01, REQ-015-02 (`automation_engine.rs`: schedule/file-change/git/local-webhook/manual triggers, strict `HeadlessPermissionProfile` cap & revocation, exponential retry backoff, durable history surviving restart, app-closed missed-run reconciliation)  (REQ-015-01, REQ-015-02)
  - blocked by: TASK-015-01 · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_015_` · status: done

## Phase C - Fallback and degradation

- [x] TASK-015-03 Implement fallback and degradation paths from spec section 8 (unavailable trigger queueing + notice, notification failure durable in-app unread notice, sibling failure isolation, duplicate trigger idempotency dedup, DST/backward clock safety)  (REQ-015-01, REQ-015-02)
  - blocked by: TASK-015-02 · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_015_` · status: done

## Phase D - Integration and UI

- [x] TASK-015-04 Integrate headless automation runs & missed-run deliveries with `AxionStore` (`TABLE_AUTOMATIONS`, `TABLE_AUTOMATION_RUNS`) and `MissionControlView`  (AC-015-01, AC-015-02, AC-015-03)
  - blocked by: TASK-015-02, TASK-015-03 · verify: `cargo test -p axion-app --test workflows_m8_e2e_ui` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-015-05 Evidence: fmt, clippy, tests, docs, traceability, ledger rows  (AC-015-01, AC-015-02, AC-015-03)
  - blocked by: TASK-015-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
