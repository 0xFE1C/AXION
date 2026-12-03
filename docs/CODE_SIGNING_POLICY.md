# AXION Code Signing Policy

This document describes the code signing architecture, cryptographic keys, privacy guarantees, and team governance for **AXION Desktop AI Workbench** (`https://github.com/0xFE1C/AXION`).

---

## 1. SignPath Foundation (Free Open-Source Windows Signing)

AXION qualifies for free Authenticode code signing via **SignPath Foundation** for open-source projects:

> **Attribution:** Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

### Project & Governance Details
- **Repository:** `https://github.com/0xFE1C/AXION`
- **Project Licenses:** `Apache-2.0` (`LICENSE`) + `LicenseRef-Slint-Royalty-free-2.0` (`THIRD_PARTY_NOTICES.md`) per [ADR-0001](../.specs/decisions/ADR-0001-license.md).
- **CI-Only Reproducible Signing Policy:** Signed binaries and installers are built **strictly inside GitHub Actions CI** from locked dependencies (`--locked`, `SOURCE_DATE_EPOCH`) using [`.github/workflows/release.yml`](../.github/workflows/release.yml). Local developer code signing is never permitted for public releases.
- **Team Roles (`SignPath Signing Policy`):**
  - **Author:** `@0xFE1C` (repository owner; builds and submits unsigned artifacts exclusively from GitHub Actions `main` / release tags).
  - **Reviewer:** `@0xFE1C` (reviews diff, `cargo-audit`, `cargo-deny`, CycloneDX 1.5 SBOM, and 3-OS test status).
  - **Approver:** `@0xFE1C` (manually approves release signing requests in SignPath before Authenticode signature application).

### Privacy Policy (Required by SignPath Foundation)
- **Telemetry Off by Default (`NFR-020-03`):** AXION is a local-first application. Telemetry is **strictly disabled by default** (`0` bytes transmitted) and does not transmit user data, telemetry, or crash diagnostics to remote servers unless the user explicitly opts in or explicitly reviews and approves a redacted crash report.
- **No Secret Leakage:** API keys and provider tokens live exclusively in the OS keychain and are automatically redacted from logs, screenshots, telemetry payloads, settings exports, and local crash dumps.

---

## 2. Production Ed25519 Auto-Update & Linux Manifest Key (Live)

- **Key ID (`PRODUCTION_UPDATE_KEY_ID`):** `axion-release-2026-v1`
- **Public Key (PEM):** [`packaging/keys/axion-release-2026-v1.pub.pem`](../packaging/keys/axion-release-2026-v1.pub.pem)
- **Public Key (32-byte raw Ed25519 hex, pinned in updater):**
  `16f21df9266c197be76ad9b71aa597502bd176a73024887b384d6286a6e480a3`
- **Private Key Storage:**
  - Encrypted/restricted local backup: `~/.config/axion/signing/axion-release-2026-v1.pkcs8.{pem,der}` (`chmod 600`, never stored inside this repository).
  - CI Secret: `AXION_UPDATE_SIGNING_KEY_PKCS8` in GitHub Actions Secrets (`0xFE1C/AXION`).

---

## 3. How to Enable Full 3-OS Public Signed Releases (`v0.1.0`)

### Step A — Windows Authenticode (Free via SignPath Foundation)
1. Apply at **https://signpath.org/** using GitHub account `@0xFE1C` and link `https://github.com/0xFE1C/AXION` (referencing this `docs/CODE_SIGNING_POLICY.md` as the public Code Signing Policy URL).
2. In SignPath, configure a project + signing policy connected to `.github/workflows/release.yml`, and save the generated token into GitHub Actions Secrets as `SIGNPATH_API_TOKEN` (alongside enabling the `signpath/github-action-submit-signing-request` step).
3. *(Alternative commercial path)* Configure `WINDOWS_SIGN_CERT_PFX` for Authenticode signing.

### Step B — macOS Developer ID + Notarization
1. Enroll in the [Apple Developer Program](https://developer.apple.com/programs/) (\$99/year) to obtain a **Developer ID Application** certificate and App Store Connect notarization API key.
2. Add `APPLE_SIGN_CERT_P12` and `APPLE_NOTARY_KEY` to GitHub Actions Secrets.

### Step C — Tag & Release
Once both Windows and macOS signing credentials are configured (the Ed25519 manifest key `AXION_UPDATE_SIGNING_KEY_PKCS8` is already active), push a release tag (e.g., `git tag v0.1.0 && git push origin v0.1.0`). `.github/workflows/release.yml` automatically passes the `REQ-020-01` §8 gate. Until Windows and macOS credentials are configured, public `v*` tag promotion remains safely blocked and only `UNSIGNED-INTERNAL-ONLY` builds + Ed25519-signed SBOM manifests are produced.
