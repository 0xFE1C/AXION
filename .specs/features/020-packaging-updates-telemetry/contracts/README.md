# Contracts - Feature 020 - Packaging, updates, and telemetry

Status: **Normative (M11 / Gate G6)** · Last updated: 2026-12-02

## Implemented contracts (`crates/axion-services/src/release.rs`)

1. **`PackagerPort` (`REQ-020-01`)**
   - **Preferred:** `SignedReleasePackager` — validates all 6 OS targets and packaging descriptors, attaches OS signature/notarization metadata, generates a deterministic CycloneDX 1.5 SBOM from `Cargo.lock`, and signs `SignedReleaseManifest` with Ed25519 (`ring::signature::ED25519`).
   - **Boring fallback (§8):** `UnsignedInternalPackager` — invoked automatically when signing credentials are unavailable; labels every artifact `UNSIGNED-INTERNAL-ONLY`, marks `public_release_blocked = true`, and refuses public release promotion.
2. **`UpdateChannelPort` (`REQ-020-02`, `ADR-0017`)**
   - **Preferred:** `SignedManifestUpdater` — verifies pinned Ed25519 manifest signature, checks `revoked_key_ids`, rejects version downgrades, verifies payload SHA-256 + BLAKE3 digests, enforces offline/disk-space preconditions, performs atomic swap with `.bak` backup + `update-journal.json`, and rolls back automatically on failed post-install health check or interrupted crash (`NFR-020-04`).
   - **Boring fallback (§8):** `ManualDownloadFallback` — leaves the active binary untouched and returns a structured manual download URL + expected SHA-256 verification instructions whenever verification fails or the host is offline.
3. **`TelemetryClient` (`REQ-020-02`, `NFR-020-03`)**
   - Off by default (`TelemetryConfig::default().enabled == false`).
   - Provides `inspect_pending_payload()` returning pretty-printed redacted JSON and blocks any event containing secret patterns.
4. **`LocalCrashReporter` (`REQ-020-02`)**
   - Persists redacted crash dumps locally (`sent == false`), redacts credential patterns before writing, and blocks upload with `ReleaseError::CrashReviewRequired` until explicit user review and approval.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned manifest schema (`schema_version = 1`, `CycloneDX 1.5`, `Ed25519` per RFC 8032).
- Untrusted update payloads and manifests are verified cryptographically before touching the installed binary.
- No secret crosses a contract boundary or enters telemetry/crash reports.
