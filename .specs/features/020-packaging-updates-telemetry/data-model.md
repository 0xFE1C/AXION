# Data Model - Feature 020 - Packaging, updates, and telemetry

Status: **Normative (M11 / Gate G6)** · Last updated: 2026-12-02

## Entities

1. **`ReleaseArtifactTarget`** — Enum covering all 6 required release artifacts (`WindowsMsi`, `MacOsNotarizedDmg`, `LinuxAppImage`, `LinuxDeb`, `LinuxRpm`, `LinuxFlatpak`).
2. **`ReleaseArtifact`** — Target descriptor with filename, packaging descriptor path, byte length, SHA-256 hex digest, BLAKE3 hex digest, OS signature/notarization status (`SignedAndNotarized`, `SignedAuthenticode`, `SignedGpgOrEd25519`, `UnsignedInternalOnly`), and build label.
3. **`SignedReleaseManifest`** — Versioned JSON manifest (`schema_version = 1`, `app_version`, `key_id`, `published_at_utc`, `artifacts`, `sbom_sha256`, `manual_download_url`, `public_release_blocked`, `ed25519_signature_hex`).
4. **`CycloneDxSbom`** — Deterministic CycloneDX 1.5 JSON bill of materials parsed from `Cargo.lock` with canonically sorted `(name, version)` package purls (`pkg:cargo/<name>@<version>`).
5. **`UpdateJournalRecord`** — Durable on-disk transaction journal (`install_dir/update-journal.json`) recording `from_version`, `to_version`, `backup_path`, `phase` (`Staged` | `Swapped` | `Committed` | `RolledBack`), and `last_error` so crashes mid-update cleanly roll back on restart (`NFR-020-04`).
6. **`LocalCrashReport`** — Local-only redacted crash record (`report_id`, `app_version`, `os`, `panic_summary`, `redacted_backtrace`, `redacted_secret_count`, `user_reviewed_and_approved`, `submitted`).
7. **`TelemetryConfig` & `TelemetryEvent`** — Opt-in-only configuration (`enabled: false` by default, `NFR-020-03`) and inspectable non-PII metric records validated against secret patterns before queuing.

## Keys and indexes

- Manifest verification keys are pinned by `key_id` (32-byte Ed25519 public key) with an explicit `revoked_key_ids` set.
- Local crash reports are stored per `report_id` under `<app_data>/crash-reports/<report_id>.json`.
- Update journal resides alongside the install root at `<install_dir>/update-journal.json`.

## Migrations and retention

- `SignedReleaseManifest.schema_version` is strictly checked (`== 1`).
- Backup binaries (`*.bak`) are retained until post-install health check passes; crash reports remain local until deleted or explicitly reviewed and sent by the user.

## Privacy

- No secrets in manifests, SBOMs, telemetry payloads, or crash dumps (Constitution Art. III.4).
- Telemetry is off by default (`0` bytes emitted) and every pending payload is human-inspectable JSON before any opt-in transmission.
