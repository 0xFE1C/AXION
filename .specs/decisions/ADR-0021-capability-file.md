# ADR-0021 — Capability-File Format, Signing, Rollout, and Offline Fallback

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Ladder constants, headers, client IDs, browser pins, and shim rules break without a release; the file must be patchable but cannot brick the app.

## Options considered

- A: hard-coded constants per release (rejected: slow patch latency).
- B: signed, versioned capability file with compiled-in defaults and last-good cache (adopted).
- C: unsigned remote config (rejected: supply-chain risk).

## Decision

Adopt B. The file is canonical JSON with a schema version, issued-at, expiry, and a monotonic revision; it is signed with Ed25519 and verified before use. Contents may flip levels, reorder the ladder, and update client IDs, headers, fingerprints, and browser pins. Shim rules are removed with L6 (ADR-0026). Offline uses the last verified cache, then compiled-in defaults. Invalid or expired files never replace a good cache; a stale file never bricks the app. Rollout is staged by revision and recorded in the audit log.

## Fallback if the decision fails

If verification fails or the file is stale, keep the last good copy and show a health warning; if no copy exists, use compiled-in defaults.

## Consequences

Positive: fast patching. Negative: signing-key custody and schema evolution. Follow-ups: key rotation; contract tests for downgrade/rollback.

## References

- REQ-005-05/06, 021-03
- seed 1.11
- R03/R14

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
