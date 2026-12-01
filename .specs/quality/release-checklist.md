# Release Checklist

Status: Draft placeholder (Phase 6, before G6) · Seed §2.5, Article VI

## Product

- [ ] Every acceptance criterion passes on Windows, macOS, and Linux.
- [ ] Every listed provider has at least one green ladder level in CI; provider map re-verified.
- [ ] Threat-model items closed; sandbox guarantee table matches the UI text.
- [ ] Performance budgets measured on the reference hardware (decision #7).
- [ ] Accessibility and WCAG AA contrast pass in all nine themes.
- [ ] User and contributor documentation shipped; "Path when blocked" exists for every requirement.

## Supply chain

- [ ] `cargo-deny` and `cargo-audit` clean; ADR-0001 license option recorded and notices shipped.
- [ ] SBOM generated; downloads pinned with checksums; third-party license consents recorded.
- [ ] Reproducible builds verified.

## Packaging

- [ ] Signed Windows installers; notarized macOS builds; AppImage/deb/rpm/Flatpak.
- [ ] Auto-update signature verification and rollback tested.
- [ ] Telemetry off by default and payload inspectable; crash reports sent only after review.
- [ ] Kill switch and audit log verified in the release build.

## Gates

- [ ] G0–G5 reports approved in writing.
- [ ] No open `[NEEDS CLARIFICATION]` on a shipped feature.
- [ ] Blocked-report blocks present for any declared limitation, with issue IDs.
