# Feature 020 - Packaging, updates, and telemetry

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M11 · Depends on: none · Personas: P1, P2, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Signed installers, notarized macOS builds, Linux packages, verified updates with rollback, and telemetry that is off by default and inspectable.

## 2. Goals and non-goals

### Goals

- Signed installers on all three OSes.
- Verified updates with rollback.
- Off-by-default telemetry and local crash reports.

### Non-goals

- App store distribution.
- Hosted analytics.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: signed installers on all three OSes.
- As a knowledge worker (P2), I want the following outcome: verified updates with rollback.
- As a constrained-environment user (P6), I want the following outcome: off-by-default telemetry and local crash reports.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-020-01 | The release shall ship signed installers for Windows, notarized macOS builds, and Linux packages (AppImage, deb, rpm, Flatpak). | MUST | seed §4.4 |
| REQ-020-02 | Auto-update shall verify signatures and support rollback; telemetry shall be off by default, opt-in, and inspectable; crash reports shall be stored locally and sent only after user review. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-020-01 | Given a release build, when packaging completes, then every listed artifact is produced and signature/notarization verification passes. | REQ-020-01 | installer + update rollback |
| AC-020-02 | Given an update, when installed, then the signature is verified and a failed update rolls back; telemetry is off by default and its payload is inspectable; crash reports stay local until reviewed. | REQ-020-02 | installer + update rollback |
| AC-020-03 | Given a tampered update package, when the updater verifies it, then installation is refused and the current version remains. | REQ-020-02 | tampered-update test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-020-01 | Reproducible builds. | Measured per test strategy and the feature plan |
| NFR-020-02 | SBOM shipped. | Measured per test strategy and the feature plan |
| NFR-020-03 | No telemetry by default. | Measured per test strategy and the feature plan |
| NFR-020-04 | Rollback restores the previous version. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Offline update.
- Revoked signing key.
- Disk full.
- Crash during update.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-020-01 | If signing credentials are unavailable, ship unsigned internal builds clearly labeled and block public release. |
| REQ-020-02 | If update verification fails, keep the current version and show a manual download path. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- App store distribution.
- Hosted analytics.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Distribution channels and certificates (open decision #14).]
- Resolved at G2 (2026-12-01): telemetry is off by default and opt-in; the payload remains inspectable.

---
Traceability: REQ-020-01, REQ-020-02 -> AC-020-01, AC-020-02, AC-020-03. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
