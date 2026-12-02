# Tasks - Feature 013 - Skills and marketplace

Status: **DONE (M8 — verified 2026-12-02)**.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-013-01 [P] Write acceptance tests for AC-013-01, AC-013-02, AC-013-03 (`crates/axion-services/tests/workflows_m8_acceptance.rs`)  (AC-013-01, AC-013-02, AC-013-03)
  - blocked by: none · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_013_` · status: done

## Phase B - Preferred implementation

- [x] TASK-013-02 Implement preferred path for REQ-013-01, REQ-013-02 (`skills_marketplace.rs`: Open Agent Skills layout validation, lazy async on-demand loading, in-app editing, real Ed25519 signature creation & verification via `ring`, mandatory user review before install/update, sandboxed execution via `SandboxedExecutor`)  (REQ-013-01, REQ-013-02)
  - blocked by: TASK-013-01 · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_013_` · status: done

## Phase C - Fallback and degradation

- [x] TASK-013-03 Implement fallback and degradation paths from spec section 8 (disabled invalid layout with exact schema error & fix link, unverified signature read-only inspection only, revoked skill refusal, offline signed registry cache, permission-escalation denial + audit log)  (REQ-013-01, REQ-013-02)
  - blocked by: TASK-013-02 · verify: `cargo test -p axion-services --test workflows_m8_acceptance tst_013_` · status: done

## Phase D - Integration and UI

- [x] TASK-013-04 Integrate skill review records and `TABLE_SKILLS_AND_PROCEDURES` / `TABLE_AUDIT_LOG` / Mission Control review cards  (AC-013-01, AC-013-02, AC-013-03)
  - blocked by: TASK-013-02, TASK-013-03 · verify: `cargo test -p axion-app --test workflows_m8_e2e_ui` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-013-05 Evidence: fmt, clippy, tests, docs, traceability, ledger rows  (AC-013-01, AC-013-02, AC-013-03)
  - blocked by: TASK-013-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
