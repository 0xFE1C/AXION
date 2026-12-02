# Tasks - Feature 020 - Packaging, updates, and telemetry

Status: **Implemented (M11 / Gate G6 Ready)** · Last updated: 2026-12-02
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-020-01 [P] Write acceptance tests for AC-020-01, AC-020-02, AC-020-03 (`crates/axion-services/tests/release_m11_acceptance.rs`) (AC-020-01, AC-020-02, AC-020-03)
  - blocked by: none · verify: `cargo test -p axion-services --test release_m11_acceptance` · status: done

## Phase B - Preferred implementation

- [x] TASK-020-02 Implement preferred path for REQ-020-01, REQ-020-02 (`crates/axion-services/src/release.rs`, `packaging/*`, `.github/workflows/release.yml`) (REQ-020-01, REQ-020-02)
  - blocked by: TASK-020-01 · verify: `cargo test -p axion-services --test release_m11_acceptance` · status: done

## Phase C - Fallback and degradation

- [x] TASK-020-03 Implement fallback and degradation paths from spec section 8 (`UnsignedInternalPackager`, `ManualDownloadFallback`, offline/disk-full/revoked-key/crash-recovery) (REQ-020-01, REQ-020-02)
  - blocked by: TASK-020-02 · verify: `cargo test -p axion-services --test release_m11_acceptance` · status: done

## Phase D - Integration and UI

- [x] TASK-020-04 Integrate contracts, 3-OS packaging manifests, release workflow signing gate, and close remaining 001/002 AC coverage to 134/134 (AC-020-01, AC-020-02, AC-020-03)
  - blocked by: TASK-020-02, TASK-020-03 · verify: `cargo test --workspace` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-020-05 Evidence: fmt, clippy, tests, docs, traceability, CycloneDX 1.5 SBOM, Gate G6 report (AC-020-01, AC-020-02, AC-020-03)
  - blocked by: TASK-020-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
