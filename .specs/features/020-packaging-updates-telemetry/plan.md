# Plan - Feature 020 - Packaging, updates, and telemetry

Status: **Implemented (M11 / Gate G6 ready)** · Owner: release-engineering · Last updated: 2026-12-02
Milestone: M11 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md)

## 1. Summary and approach

Feature 020 delivers AXION's release engineering, cryptographically verified update pipeline, reproducible SBOM generation, off-by-default inspectable telemetry, and local-first crash reporting without introducing any hosted account system or new third-party crates:

1. **Three-OS packaging & release pipeline (`REQ-020-01`):**
   - Windows MSI (`packaging/windows/axion.wxs`, Authenticode signing hook).
   - macOS 13+ `.app`/`.dmg` (`packaging/macos/Info.plist`, Developer ID `codesign` + `notarytool` notarization hook).
   - Linux packages (`packaging/linux/axion.desktop`, `packaging/linux/io.axion.Workbench.yml` covering AppImage, `.deb`, `.rpm`, and Flatpak).
   - GitHub Actions release pipeline (`.github/workflows/release.yml`) wired to validate SDD/advisories/licenses, build all three OS targets, emit a deterministic CycloneDX 1.5 SBOM, sign `release-manifest.json` with Ed25519 (`ADR-0017`), and **block public release publication** whenever OS or manifest signing credentials are absent — shipping only explicitly labeled `UNSIGNED-INTERNAL-ONLY` build artifacts (`REQ-020-01` §8).
2. **Cryptographically verified updates with atomic rollback (`REQ-020-02`, `ADR-0017`, `NFR-020-04`):**
   - Implemented in `crates/axion-services/src/release.rs` reusing `ring::signature::ED25519`, `ring::digest::SHA256`, and `blake3` (already in `Cargo.lock`; zero new dependencies).
   - `SignedManifestUpdater` verifies pinned Ed25519 signatures, checks a revoked-key denylist, rejects version downgrades, verifies payload SHA-256 + BLAKE3 digests, enforces offline and disk-space guards, writes a crash-recovery journal before staging, swaps atomically while preserving the prior binary backup, runs a post-install health check, and automatically restores the previous binary on health failure or interrupted update crash (`NFR-020-04`).
   - Boring fallback `ManualDownloadFallback` surfaces a clean manual download URL and SHA-256 verification instructions while keeping the current version untouched whenever verification fails or the host is offline (`REQ-020-02` §8).
3. **Reproducible CycloneDX 1.5 SBOM (`NFR-020-01`, `NFR-020-02`):**
   - Deterministic `Cargo.lock` parser in `release.rs` sorts components canonically by `(name, version)` and emits byte-identical CycloneDX 1.5 JSON (`bomFormat = "CycloneDX"`, `specVersion = "1.5"`) across repeated runs.
4. **Off-by-default inspectable telemetry & local crash reports (`REQ-020-02`, `NFR-020-03`):**
   - `TelemetryConfig::default().enabled == false` (0 network bytes emitted by default). When explicitly opted in, every queued event is inspectable as redacted JSON via `inspect_pending_payload()` and rejects any field matching secret patterns.
   - `LocalCrashReporter` redacts credentials (`sk-*`, `AIza*`, `ghp_*`, `Bearer`, `xoxb-*`, private keys) before writing crash dumps locally and refuses transmission (`ReleaseError::CrashReviewRequired`) until the user explicitly reviews and approves submission.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | pass | Delivers 3-OS signed packaging, verified rollback updater, reproducible SBOM, opt-in telemetry, and local crash reports without hosted accounts. |
| II Architecture | pass | External effects sit behind `PackagerPort` and `UpdateChannelPort` traits (preferred + boring fallback); `axion-core` and `axion-ui` boundaries untouched. |
| III Security | pass | Real Ed25519 verification (`ring`), revoked-key denylist, downgrade protection, crash secret redaction, telemetry secret scan, zero unsigned public releases. |
| IV Connectivity | pass | Offline updates fail gracefully without corrupting the active install and offer the manual download path. |
| V Quality | pass | Every AC (`AC-020-01`..`AC-020-03`) has deterministic automated tests (`TST-020-01`..`TST-020-03`); zero `unsafe`, zero `unwrap`/`expect` in production code. |
| VI Supply chain | pass | Zero new crates added; `cargo deny check` and `cargo audit` stay 0-violation / 0-CVE; deterministic CycloneDX 1.5 SBOM ships with every release. |
| VII UX | pass | Clear `UNSIGNED-INTERNAL-ONLY` banners, manual download fallback card, inspectable telemetry JSON preview, and review-before-send crash flow. |
| VIII Governance | pass | Traceable through `ADR-0017`, `backlog.json`, `test-plan.json`, `evidence-ledger.jsonl`, and Gate G6 release report. |

## 3. Architecture and components

- **`crates/axion-services/src/release.rs`**:
  - `ReleaseArtifactTarget` (6 targets across Windows/macOS/Linux), `SigningCredentials`, `PackagerPort` (`SignedReleasePackager` preferred + `UnsignedInternalPackager` fallback), `ReleaseBundle`, `SignedReleaseManifest`.
  - `generate_ed25519_keypair()`, `sign_release_manifest()`, `verify_release_manifest()` using `ring::signature::ED25519`.
  - `generate_cyclonedx_sbom_from_cargo_lock()` deterministic CycloneDX 1.5 SBOM emitter.
  - `UpdateChannelPort` (`SignedManifestUpdater` preferred + `ManualDownloadFallback` fallback), `AtomicAppUpdater` (offline/disk-space/revoked-key/tamper checks, atomic backup/swap, crash-recovery journal, post-install health check + automatic rollback).
  - `TelemetryConfig` (off by default), `TelemetryClient` (inspectable JSON + secret guard), `LocalCrashReporter` (redacted local persistence + mandatory user-review approval gate).
- **`packaging/`**:
  - `packaging/windows/axion.wxs` (WiX v4 MSI installer)
  - `packaging/macos/Info.plist` (macOS `.app`/`.dmg` bundle & notarization metadata)
  - `packaging/linux/axion.desktop` & `packaging/linux/io.axion.Workbench.yml` (AppImage/`.deb`/`.rpm`/Flatpak descriptors)
- **`.github/workflows/release.yml`**:
  - Reproducible 3-OS build/package/SBOM/signing pipeline enforcing `REQ-020-01` §8 public-release credential gating.

## 4. Data model and storage

See [data-model.md](data-model.md). Canonical entities: `ReleaseArtifact`, `SignedReleaseManifest`, `CycloneDxSbom`, `UpdateJournalRecord`, `LocalCrashReport`, `TelemetryConsentRecord`.

## 5. Contracts

See [contracts/README.md](contracts/README.md).
- `PackagerPort`: `SignedReleasePackager` (preferred) + `UnsignedInternalPackager` (boring fallback).
- `UpdateChannelPort`: `SignedManifestUpdater` (preferred) + `ManualDownloadFallback` (boring fallback).

## 6. Key decisions (ADR links)

- [ADR-0001 license](../../decisions/ADR-0001-license.md) (Apache-2.0 + Slint Royalty-free 2.0 attribution).
- [ADR-0002 crate layout](../../decisions/ADR-0002-crate-layout.md) (service orchestration in `axion-services`; pure core/UI preserved).
- [ADR-0017 update channel and signing](../../decisions/ADR-0017-update-signing.md) (Ed25519 signed manifest + signed OS artifacts + previous-version rollback + manual fallback).

## 7. Test strategy

- `TST-020-01` (`AC-020-01`, `REQ-020-01`, `NFR-020-01..02`): verifies all 6 packaging targets + `packaging/*` descriptors, real Ed25519 signature + OS signature/notarization metadata verification, byte-identical reproducible CycloneDX 1.5 SBOM from workspace `Cargo.lock`, and `REQ-020-01` §8 unsigned-internal labeling + public-release block when signing credentials are absent.
- `TST-020-02` (`AC-020-02`, `REQ-020-02`, `NFR-020-03..04`): verifies end-to-end signed update install, automatic rollback on post-install health failure and crash-during-update recovery, off-by-default telemetry (0 bytes) + inspectable opt-in JSON + secret rejection, and local-only redacted crash reports blocked from sending until user review.
- `TST-020-03` (`AC-020-03`, `REQ-020-02`, §7–§8): verifies tampered payload refusal, tampered manifest signature refusal, revoked signing key refusal, version downgrade refusal, offline & disk-full guards, preservation of current installed binary, and manual download fallback URL.

## 8. Fallback implementations and degradation behavior

| Requirement | Preferred | Boring fallback (`spec.md` §8) |
| --- | --- | --- |
| `REQ-020-01` | `SignedReleasePackager` (Authenticode + Apple notarization + Ed25519 manifest) | `UnsignedInternalPackager` labels every artifact `UNSIGNED-INTERNAL-ONLY` and blocks public release publication (`public_release_blocked = true`). |
| `REQ-020-02` | `SignedManifestUpdater` (Ed25519 + SHA-256/BLAKE3 + atomic swap + rollback) | `ManualDownloadFallback` keeps the active version intact and surfaces the signed release manual download URL + expected SHA-256 checksum. |

## 9. Security and threat notes

Aligned with [threat-model.md](../../quality/threat-model.md):
- **Update supply chain:** Mandatory Ed25519 verification (`ring::signature::ED25519`), pinned public key, revoked-key denylist, semver downgrade refusal, and dual SHA-256 + BLAKE3 payload checks.
- **Secret leakage in crash dumps / telemetry:** Strict regex/prefix redaction on crash dumps and secret-rejection guard on opt-in telemetry events; zero secrets persisted or emitted.
- **Release gate integrity:** Unsigned internal builds can never be promoted to a public GitHub Release automatically.

## 10. Rollout, migration, rollback

- Every update backs up the active executable (`*.bak`) and writes a durable update journal (`update-journal.json`) before replacing the target binary.
- If post-install health verification fails or a crash interrupts replacement before commit, `AtomicAppUpdater::recover_or_rollback()` atomically restores the previous binary and verifies its checksum.

## 11. Risks and mitigations

- **Missing production OS code-signing certificates (Windows Authenticode EV / Apple Developer ID):** Mitigated transparently via `REQ-020-01` §8 — CI produces clearly marked `UNSIGNED-INTERNAL-ONLY` artifacts and blocks public release promotion until production secrets are provisioned in repository GitHub Actions Secrets.

## 12. Research references

- [ADR-0017](../../decisions/ADR-0017-update-signing.md) · [Threat Model](../../quality/threat-model.md) · [Provider Map](../../research/provider-compliance.md)
