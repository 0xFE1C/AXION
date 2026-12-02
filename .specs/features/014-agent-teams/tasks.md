# Tasks - Feature 014 - Agent teams

Status: **DONE (M8 — verified 2026-12-02)**.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-014-01 [P] Write acceptance tests for AC-014-01, AC-014-02, AC-014-03, AC-014-04 (`crates/axion-services/tests/workflows_m8_acceptance.rs`, `crates/axion-app/tests/workflows_m8_e2e_ui.rs`)  (AC-014-01, AC-014-02, AC-014-03, AC-014-04)
  - blocked by: none · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_014_ && cargo test -p axion-app --test workflows_m8_e2e_ui` · status: done

## Phase B - Preferred implementation

- [x] TASK-014-02 Implement preferred path for REQ-014-01, REQ-014-02, REQ-014-03 (`team_orchestrator.rs`: team definitions & sequential/parallel/supervisor patterns, isolated `GitWorktreeManager` lanes with mandatory human `MergeReviewTicket`, human checkpoints, USD/token budget caps, panic crash isolation)  (REQ-014-01, REQ-014-02, REQ-014-03)
  - blocked by: TASK-014-01 · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_014_` · status: done

## Phase C - Fallback and degradation

- [x] TASK-014-03 Implement fallback and degradation paths from spec section 8 (unavailable model/tool fallback substitution notice, non-git serialized write fallback with warning, unavailable USD cost conservative token cap, explicit merge conflict surfacing without silent auto-resolve)  (REQ-014-01, REQ-014-02, REQ-014-03)
  - blocked by: TASK-014-02 · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_014_` · status: done

## Phase D - Integration and UI

- [x] TASK-014-04 Integrate live team view, human checkpoint / merge review queue, and delivery feed in `MissionControlView` (`m8-mission-control-workflows.png`)  (AC-014-01, AC-014-02, AC-014-03, AC-014-04)
  - blocked by: TASK-014-02, TASK-014-03 · verify: `cargo test -p axion-app --test workflows_m8_e2e_ui` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-014-05 Evidence: fmt, clippy, tests, docs, traceability, screenshot `.specs/quality/evidence/m8/m8-mission-control-workflows.png`, ledger rows  (AC-014-01, AC-014-02, AC-014-03, AC-014-04)
  - blocked by: TASK-014-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
