# Tasks - Feature 010 - Embedded browser and web testing

Status: **Complete (M5)** · Verified: 2026-12-02 (9/9 Feature 010 acceptance tests + 2/2 browser compositing/picker tests green; headless Browser Dock UI verified; closes GitHub Issue #3)
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-010-01 [P] Write failing acceptance tests for AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09  (AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09)
  - blocked by: none · verify: `cargo test -p axion-runtime-browser && cargo test -p axion-app --test embedded_browser_e2e_ui` · status: done

## Phase B - Preferred implementation

- [x] TASK-010-02 Implement preferred path for REQ-010-01, REQ-010-02, REQ-010-03, REQ-010-04, REQ-010-05, REQ-010-06, REQ-010-07, REQ-010-08  (REQ-010-01, REQ-010-02, REQ-010-03, REQ-010-04, REQ-010-05, REQ-010-06, REQ-010-07, REQ-010-08)
  - blocked by: TASK-010-01 · verify: `cargo test -p axion-runtime-browser` · status: done

## Phase C - Fallback and degradation

- [x] TASK-010-03 Implement fallback and degradation paths from spec section 8  (REQ-010-01, REQ-010-02, REQ-010-03, REQ-010-04, REQ-010-05, REQ-010-06, REQ-010-07, REQ-010-08)
  - blocked by: TASK-010-02 · verify: `cargo test -p axion-runtime-browser` · status: done

## Phase D - Integration and UI

- [x] TASK-010-04 Integrate UI/contracts and enforce permissions  (AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09)
  - blocked by: TASK-010-02, TASK-010-03 · verify: `cargo test -p axion-app --test embedded_browser_e2e_ui` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-010-05 Evidence: fmt, clippy, tests, docs, traceability  (AC-010-01, AC-010-02, AC-010-03, AC-010-04, AC-010-05, AC-010-06, AC-010-07, AC-010-08, AC-010-09)
  - blocked by: TASK-010-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
