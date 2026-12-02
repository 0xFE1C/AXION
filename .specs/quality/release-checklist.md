# Release Checklist

Status: **Gate G6 Approved by Product Owner (2026-12-02 — Internal RC; public signed release gated on OS certificates per `REQ-020-01` §8)** · Seed §2.5, Article VI · Report: [g6-release-report.md](g6-release-report.md)

## Product

- [x] Every acceptance criterion passes on Windows, macOS, and Linux (**134/134 ACs**, **180/180 workspace tests**, CI Run `46886933727`).
- [x] Every listed provider has at least one green ladder level in CI (`tst_005_17`, `tst_024_01..07`); provider map re-verified; L6/L7 permanently removed (`ADR-0026`).
- [x] Threat-model items closed; sandbox guarantee table matches the UI text (`g6-release-report.md` §5, `threat-model.md`).
- [x] Performance budgets measured in automated tests (`tst_001_02`, `startup_benchmark`, `tst_003_04`, `tst_009_01/04`, `tst_018_03`).
- [x] Accessibility and WCAG AA contrast pass in all nine themes (`tst_001_01`, `tst_001_05`, `tst_001_06`, `tst_001_07`, `tst_001_08`).
- [x] User and contributor documentation shipped; "Path when blocked" exists for every requirement (`README.md`, `THIRD_PARTY_NOTICES.md`, all 23 active feature specs & plans).

## Supply chain

- [x] `cargo-deny` and `cargo-audit` clean (0 CVEs, 0 license violations, CI Run `46886933727`); ADR-0001 Apache-2.0 + Slint Royalty-free 2.0 notices shipped.
- [x] Deterministic CycloneDX 1.5 SBOM generated from `Cargo.lock` (`tst_020_01`); runtime downloads pinned with SHA-256 checksums and explicit consent (`tst_002_03`).
- [x] Reproducible locked builds verified (`Cargo.lock`, `--locked`, `SOURCE_DATE_EPOCH`, byte-identical SBOM in `tst_020_01`).

## Packaging

- [ ] Signed Windows installers; notarized macOS builds; AppImage/deb/rpm/Flatpak — **Packaging descriptors (`packaging/*`) and `.github/workflows/release.yml` are complete and verified, but public release is intentionally blocked per `REQ-020-01` §8 until production Authenticode, Apple Developer ID/notarytool, and Ed25519 signing secrets are provisioned in GitHub Actions Secrets** (see Blocked Report in [g6-release-report.md](g6-release-report.md) §6.1).
- [x] Auto-update Ed25519 signature verification, tampered/revoked/downgrade refusal, crash recovery, and atomic rollback tested (`tst_020_02`, `tst_020_03`).
- [x] Telemetry off by default (`0` bytes) and payload inspectable when opted in; crash reports redacted and stored locally until reviewed (`tst_020_02`).
- [x] Kill switch and append-only audit log verified (`permissions_sandbox_killswitch_ui`, `tst_008_*`, `tst_002_03`).

## Gates

- [x] G0–G5 (M0–M10) reports approved in writing; M11 + Gate G6 submitted for written sign-off.
- [x] No unresolved blocking spec gaps on shipped features (open decision #14 certificate provisioning tracked transparently under `REQ-020-01` §8).
- [x] Blocked-report blocks present for every declared limitation (`g6-release-report.md` §6).
