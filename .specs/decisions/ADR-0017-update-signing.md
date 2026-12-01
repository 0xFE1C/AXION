# ADR-0017 — Update Channel and Signing

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Installers must be signed, updates verified, and rollback possible without a hosted account system.

## Options considered

- A: unsigned auto-update (rejected: supply-chain risk).
- B: signed manifest + signed artifacts + previous-version rollback (adopted).
- C: manual downloads only (rejected: poor security patching).

## Decision

Adopt B. Windows uses Authenticode; macOS uses notarization; Linux ships AppImage/deb/rpm/Flatpak. The update manifest is signed (Ed25519) and pinned; the updater verifies the manifest and artifact before install, keeps the previous version for rollback, and falls back to a manual download page. No update runs without signature verification.

## Fallback if the decision fails

If verification fails or signing credentials are unavailable, keep the current version, surface a manual download path, and block public release.

## Consequences

Positive: safe patching. Negative: certificate and notarization operations. Follow-ups: G3 decision #14; release checklist.

## References

- REQ-020-01..02
- seed 1.4.6, 2.5

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
