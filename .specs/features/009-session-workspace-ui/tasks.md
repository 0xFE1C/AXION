# Tasks - Feature 009 - Session workspace UI

Status: **DONE (M1, 2026-12-01)**
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-009-01 [P] Write acceptance tests for AC-009-01..AC-009-05  (AC-009-01, AC-009-02, AC-009-03, AC-009-04, AC-009-05)
  - blocked by: none · verify: `cargo test -p axion-app --test session_workspace_acceptance --test transcript_virtualization` · status: done

## Phase B - Preferred implementation

- [x] TASK-009-02 Implement preferred path for REQ-009-01, REQ-009-02, REQ-009-03  (REQ-009-01, REQ-009-02, REQ-009-03)
  - blocked by: TASK-009-01 · verify: `cargo test -p axion-app --test session_workspace_acceptance` · status: done

## Phase C - Fallback and degradation

- [x] TASK-009-03 Implement fallback and degradation paths from spec section 8  (REQ-009-01, REQ-009-02, REQ-009-03)
  - blocked by: TASK-009-02 · verify: `cargo test -p axion-app --test session_workspace_acceptance` · status: done

## Phase D - Integration and UI

- [x] TASK-009-04 Integrate event-sourced multi-provider chat controller, composer parser, 7-tab resizable dock, and restart persistence  (AC-009-01, AC-009-02, AC-009-03, AC-009-04, AC-009-05)
  - blocked by: TASK-009-02, TASK-009-03 · verify: `cargo test -p axion-app --test session_workspace_acceptance` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-009-05 Evidence: fmt, clippy, tests, visual screenshot verification, docs, traceability  (AC-009-01, AC-009-02, AC-009-03, AC-009-04, AC-009-05)
  - blocked by: TASK-009-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
