# Gate G6 — Release Readiness & Milestone M11 Exit Report

Status: **APPROVED by Product Owner (2026-12-02 — Internal RC / `UNSIGNED-INTERNAL-ONLY`; public signed `v0.1.0` tag gated on production OS signing secrets per `REQ-020-01` §8)** · Date: 2026-12-02
Repository: `https://github.com/0xFE1C/AXION` · Branch: `main`
Commits: `face150` (M11 implementation + 134/134 ACs) · `377bd88` (TASK-020-01..05 evidence ledger)
CI Verification: **Run `46886933727` — 9/9 jobs GREEN on first attempt** (`https://github.com/0xFE1C/AXION/actions/runs/46886933727`)

---

## 1. Executive Summary

Milestone **M11 (Release — Feature `020-packaging-updates-telemetry`)** and full **Gate G6 (Traceability, Security Review, Packaging & Release Verification)** engineering work are complete and verified across **Linux, Windows, and macOS**:

| Dimension | Verified Result | Evidence |
| --- | --- | --- |
| Active features delivered | **23 / 23 DONE** (`021` permanently `removed` per [ADR-0026](../decisions/ADR-0026-remove-l6-l7.md)) | [backlog.json](../backlog.json) |
| Planned acceptance criteria (`test-plan.json`) | **134 / 134 PASSING (100.0%)** | [test-plan.json](test-plan.json) |
| Workspace test suite (local + 3-OS CI) | **180 passed, 0 failed, 0 ignored** (Linux, Windows, macOS) | [m11-local-demo.log](evidence/m11/m11-local-demo.log), [m11-final-ci.json](evidence/m11/m11-final-ci.json) |
| Baseline R00 GitHub Issues (`#1`–`#8`) | **8 / 8 CLOSED** (`0` open) | `gh issue list --state all` |
| Security advisories (`cargo-audit`) | **0 vulnerabilities** (`710` locked crates; `0` new crates in M11) | CI Run `46886933727` |
| Licenses & supply chain (`cargo-deny`) | **0 violations** (Apache-2.0 + Slint Royalty-free 2.0 notices) | CI Run `46886933727`, [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) |
| SDD validator (`validate_specs.py`) | **OK** (`24` features, `100` REQs, `134` ACs, `116` tasks, `7` gates, `12` milestones) | CI Run `46886933727` |
| Rust hygiene & ADR-0002 boundaries | `0` warnings (`-D warnings`), `0` `unsafe`, `0` prod `unwrap`/`expect`, `axion-core` & `axion-ui` boundaries clean | CI Run `46886933727` |
| Public release signing certificates | **BLOCKED (explicit `REQ-020-01` §8 gate)** — production Authenticode / Apple Developer ID / Ed25519 secrets not yet provisioned; public tag releases are automatically blocked while clearly marked `UNSIGNED-INTERNAL-ONLY` artifacts are supported | See §6 Blocked Report |

---

## 2. Milestone M11 Deliverables (`020-packaging-updates-telemetry`)

1. **Normative Feature 020 Spec Artifacts:**
   - [plan.md](../features/020-packaging-updates-telemetry/plan.md), [data-model.md](../features/020-packaging-updates-telemetry/data-model.md), [contracts/README.md](../features/020-packaging-updates-telemetry/contracts/README.md), [tasks.md](../features/020-packaging-updates-telemetry/tasks.md) aligned with [ADR-0017](../decisions/ADR-0017-update-signing.md).
2. **Cryptographically Verified Release, Updater & Telemetry Engine (`crates/axion-services/src/release.rs`, zero new crates):**
   - **Real Ed25519 Manifest Signing & Verification** (`ring::signature::ED25519`, `ring::digest::SHA256`, `blake3`): pinned public-key verification, revoked-key denylist (`AXION_ERR_UPDATE_KEY_REVOKED`), semver downgrade refusal (`AXION_ERR_UPDATE_DOWNGRADE_REFUSED`), and dual SHA-256 + BLAKE3 artifact verification (`AXION_ERR_UPDATE_TAMPERED`).
   - **`PackagerPort` (`REQ-020-01`):** `SignedReleasePackager` (preferred: verifies all 6 OS targets & descriptors, emits deterministic CycloneDX 1.5 SBOM, signs manifest with Ed25519) + `UnsignedInternalPackager` (boring fallback §8: labels all artifacts `UNSIGNED-INTERNAL-ONLY` and sets `public_release_blocked = true`).
   - **Reproducible CycloneDX 1.5 SBOM (`NFR-020-01`, `NFR-020-02`):** `generate_cyclonedx_sbom_from_cargo_lock()` parses the live workspace `Cargo.lock` into canonically sorted `pkg:cargo/<name>@<version>` components, verified byte-identical across repeated runs.
   - **`UpdateChannelPort` (`REQ-020-02`, `NFR-020-04`):** `SignedManifestUpdater` (preferred: offline & disk-space guards, Ed25519 + SHA-256/BLAKE3 checks, `.bak` backup + durable `update-journal.json`, atomic swap, post-install health probe with automatic previous-version rollback, and interrupted-crash recovery) + `ManualDownloadFallback` (boring fallback §8: keeps active version intact and surfaces verified HTTPS manual download URL + expected SHA-256).
   - **Off-by-Default Inspectable Telemetry (`NFR-020-03`):** `TelemetryConfig::default().enabled == false` (`0` bytes emitted by default); opt-in `TelemetryClient` exposes human-inspectable JSON (`inspect_pending_payload()`) and rejects secret patterns (`AXION_ERR_TELEMETRY_SECRET_DETECTED`).
   - **Local-First Redacted Crash Reporter (`REQ-020-02`):** `LocalCrashReporter` redacts credentials (`sk-*`, `AIza*`, `ghp_*`, `Bearer`, etc.) to `[REDACTED]` before local disk persistence and blocks upload (`AXION_ERR_CRASH_REVIEW_REQUIRED`) until explicit user review and approval.
3. **3-OS Packaging Descriptors & Release Workflow:**
   - Windows MSI: [`packaging/windows/axion.wxs`](../../packaging/windows/axion.wxs)
   - macOS 13+ `.app` bundle & notarization metadata: [`packaging/macos/Info.plist`](../../packaging/macos/Info.plist)
   - Linux desktop & Flatpak manifests: [`packaging/linux/axion.desktop`](../../packaging/linux/axion.desktop), [`packaging/linux/io.axion.Workbench.yml`](../../packaging/linux/io.axion.Workbench.yml)
   - 3-OS release pipeline with signing-secret gate: [`.github/workflows/release.yml`](../../.github/workflows/release.yml)

---

## 3. Closure of Remaining Feature 001 & 002 ACs (134/134 = 100%)

In addition to `TST-020-01..03`, all 12 previously `planned` M0/M1 tests in [test-plan.json](test-plan.json) were implemented and verified end-to-end:

- **Feature `001` (`TST-001-01, 03, 04, 05, 07, 08`):**
  - Eliminated all 6 remaining hard-coded hex literals outside [`ui/theme.slint`](../../ui/theme.slint) (`bg-scrim`, `on-danger`, palette status tokens, and typography/spacing/elevation/motion tokens) — source scan confirms **0 hard-coded hex values** across all non-theme `.slint` files (`AC-001-01`).
  - Upgraded `AppWindow` Ctrl/Cmd+K Command Palette with live fuzzy search (`fuzzy_search_command_palette`) and action execution (`AC-001-04`, `AC-001-07`).
  - Extended `ActionArea` / `AxionButton` / `UnifiedComposer` with `disabled-reason` & `disabled-next-action` exposed on hover, focus, and accessibility metadata, plus complete catalog + static `.slint` disabled-control audit (`AC-001-05`, `AC-001-08`).
  - Headless rendering verified across all 5 shell routes (`home`, `workbench`, `mission_control`, `settings`, `onboarding`) with collapsible sidebar and right dock (`AC-001-03`).
- **Feature `002` (`TST-002-01..06`):**
  - Added `OnboardingService::reset_for_rerun`, `prepare_and_record_runtime_download_consent` (size/source/SHA-256/license disclosure + explicit consent + disk/virtualization preflight + audit log + §8 fallback), `recommend_local_models` (hardware capability check + curated Ollama model picker + §8 low-RAM offline fallback), and `SettingsService::export_settings_without_secrets` (keychain exclusion + explicit omitted-field manifest + secret scan).
  - Verified live across all 12 bundled locale catalogs (English + all 11 first-class locales) and real local mock Ollama streaming end-to-end turns with zero API keys (`crates/axion-app/tests/release_g6_shell_onboarding_acs.rs`).

---

## 4. Gate G6 Verification Matrix

### 4.1 Three-OS CI Run `46886933727` (`377bd88`)

| CI Job | Platform | Result | Duration |
| --- | --- | --- | --- |
| `Format` | `ubuntu-latest` | **success** | 16s |
| `SDD Validator` | `ubuntu-latest` | **success** | 6s |
| `Core & UI Dependency Boundary (ADR-0002)` | `ubuntu-latest` | **success** | 18s |
| `Clippy` (`--all-targets -- -D warnings`) | `ubuntu-latest` | **success** | 1m39s |
| `Licenses & Supply Chain (cargo-deny)` | `ubuntu-latest` | **success** | 23s |
| `Security Advisories (cargo-audit)` | `ubuntu-latest` | **success** | 17s |
| `Test (linux)` | `ubuntu-latest` | **success** | 6m24s |
| `Test (macos)` | `macos-latest` | **success** | 7m38s |
| `Test (windows)` | `windows-latest` | **success** | 9m53s |

### 4.2 Local Full-Workspace Verification (`m11-local-demo.log`)

- All 11 workspace crates (`axion-core`, `axion-storage`, `axion-providers`, `axion-codegraph`, `axion-runtime-browser`, `axion-runtime-desktop`, `axion-runtime-mobile`, `axion-runtime-office`, `axion-services`, `axion-ui`, `axion-app`): **180 passed, 0 failed, 0 ignored**.
- Fresh debug desktop binary built cleanly (`target/debug/axion-app`).
- New M11 + G6 acceptance suite log: [f020-release-and-g6-acs.log](evidence/m11/f020-release-and-g6-acs.log) (`3/3` Feature `020` + `12/12` Features `001`/`002` = `15/15` passed).

---

## 5. Gate G6 Threat Model & Security Audit ([threat-model.md](threat-model.md))

| Threat ([threat-model.md](threat-model.md) §3) | Mitigation & Gate G6 Verification | Status |
| --- | --- | --- |
| Prompt injection via web/tool/document content | Untrusted-data isolation, fresh HITL approval, egress allowlist (`tst_008_*`, `tst_010_*`, `tst_016_*`) | Verified |
| Secret leakage in logs/screenshots/crash dumps/exports | Keychain-only storage, log/crash redaction, secret-free settings export + telemetry secret scan (`tst_002_04`, `tst_005_10`, `tst_020_02`) | Verified |
| Sandbox escape (shell/file tools) | Per-OS confinement (Landlock+seccomp / App Sandbox+Seatbelt / AppContainer+job object), escape suite (`tst_008_*`) | Verified (with documented OS residual risks) |
| Malicious skill or MCP server | Ed25519 signed skill marketplace, project-trust gating, directory allowlist, per-tool permissions (`tst_004_*`, `tst_013_*`) | Verified |
| Browser takeover / page impersonation | Isolated profile, visible AI indicator, click-to-takeover, domain rules (`tst_010_*`) | Verified |
| Credential reuse breaks source app | Read-only import, provider refresh, source-integrity verification (`tst_005_16`) | Verified |
| Capability-file tampering / downgrade | Ed25519 signature + revision monotonicity + last-good cache (`tst_005_05`) | Verified |
| Update supply chain | Pinned Ed25519 manifest signature, revoked-key check, downgrade refusal, SHA-256 + BLAKE3 payload checks, atomic rollback, manual download fallback (`tst_020_01`..`03`) | Verified (public signing secrets pending PO provisioning; see §6) |
| Shim local abuse (`021` L6/L7) | Permanently removed by [ADR-0026](../decisions/ADR-0026-remove-l6-l7.md); verified absent (`tst_005_11`) | N/A (Removed) |
| Turn-queue replay / duplication | Idempotent turn IDs, durable attempt ledger, backoff, network-pull recovery (`tst_023_*`) | Verified |
| Agent-team cross-contamination | Isolated Git worktrees, reviewed merges, per-agent budgets (`tst_014_*`) | Verified |
| Provider account restriction | Quota-only rotation, mandatory non-official disclosure, clean L3 path (`tst_005_09`, `tst_005_15`) | Verified |

---

## 6. Blocked Reports (`AGENTS.md` §8.7 — Honest Disclosure)

### 6.1 Production OS Signing & Notarization Certificates (Blocks Public Release Tag)

```text
Blocked: Publicly signed Windows Authenticode MSI, notarized macOS .dmg, and production Ed25519 signed public GitHub Release
Tried: Implemented full 3-OS packaging descriptors (packaging/windows/axion.wxs, packaging/macos/Info.plist, packaging/linux/*), deterministic CycloneDX 1.5 SBOM, real ring::signature::ED25519 manifest signing/verification, and .github/workflows/release.yml with signing-secret gates (verified in crates/axion-services/tests/release_m11_acceptance.rs and CI Run 46886933727).
Result: Production signing secrets (WINDOWS_SIGN_CERT_PFX, APPLE_SIGN_CERT_P12, APPLE_NOTARY_KEY, AXION_UPDATE_SIGNING_KEY_PKCS8) are not provisioned in the repository's GitHub Actions Secrets; therefore .github/workflows/release.yml and UnsignedInternalPackager intentionally block public tag release publication.
Ships instead: Clearly labeled UNSIGNED-INTERNAL-ONLY internal build artifacts with SHA-256 checksums and deterministic CycloneDX 1.5 SBOM, plus full local/CI cryptographic verification using ephemeral Ed25519 keys.
User loses: OS-trusted zero-warning public installer downloads (SmartScreen / macOS Gatekeeper) until production certificates are provisioned.
Issue: Gate G6 Open Decision #14 (distribution channels & certificates in .specs/features/020-packaging-updates-telemetry/spec.md §12) — resolved immediately once Product Owner provisions signing secrets in GitHub Actions Secrets and approves a v0.1.0 release tag.
```

### 6.2 Previously Recorded Platform / Supply-Chain Residual Boundaries

- **macOS third-party confinement:** Documented in [threat-model.md](threat-model.md) §4 (App Sandbox applies to signed helpers; Seatbelt is best-effort).
- **M9 RustSec CVE exclusions:** `docx-rs 0.4.22` and `typst`/`hayagriva` (`citationberg -> quick-xml 0.38.4`) intentionally excluded in favor of pure-Rust zero-CVE OOXML (`zip 9.9` + `quick-xml 0.42`) and `biblatex 0.12` + `lopdf 0.47` (documented in [g5-m9-report.md](g5-m9-report.md)).

---

## 7. Release Checklist Summary ([release-checklist.md](release-checklist.md))

- **Product:** 6 / 6 checked.
- **Supply chain:** 3 / 3 checked (`cargo-deny` clean, `cargo-audit` 0 CVEs, deterministic CycloneDX 1.5 SBOM, reproducible `--locked` builds).
- **Packaging:** 3 / 4 checked; 1 / 4 (`Signed Windows installers; notarized macOS builds`) explicitly gated on Product Owner certificate provisioning per §6.1.
- **Gates:** G0–G5 approved; Gate G6 ready for written Product Owner sign-off.

---

## 8. Product Owner Sign-Off Record (Gate G6)

- **Decision:** **APPROVED** by Product Owner on `2026-12-02` (`Internal RC / UNSIGNED-INTERNAL-ONLY` distribution authorized; public signed `v0.1.0` tag remains gated on provisioning `WINDOWS_SIGN_CERT_PFX`, `APPLE_SIGN_CERT_P12`, `APPLE_NOTARY_KEY`, and `AXION_UPDATE_SIGNING_KEY_PKCS8` in GitHub Actions Secrets per `REQ-020-01` §8 and `ADR-0017`).
- **Live 3-OS Internal RC Release Pipeline Verified:** Run `46900948607` (`https://github.com/0xFE1C/AXION/actions/runs/46900948607`, commit `d120150`, [m11-release-rc-run.json](evidence/m11/m11-release-rc-run.json)) — **5/5 jobs GREEN** (`Release Gate`, `Package Linux`, `Package macOS`, `Package Windows`, `CycloneDX 1.5 SBOM & Ed25519 Manifest Signing Gate`), uploading `dist-linux`, `dist-macos`, `dist-windows`, and `release-sbom-and-gate` (`axion-sbom.cdx.json` + `RELEASE_GATE_STATUS.txt`), while also catching and fixing the `cargo-audit` DB isolation in `release.yml` (`9ef2290`) and adding the root Apache-2.0 `LICENSE` file (`d120150`, ADR-0001).
- **Next operational step when ready for public `v0.1.0`:** Provision the 4 production signing secrets in GitHub Actions Secrets and push tag `v0.1.0` to trigger [`.github/workflows/release.yml`](../../.github/workflows/release.yml).
