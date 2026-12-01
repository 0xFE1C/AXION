# ADR-0019 — Skills Trust Model

Status: **Accepted (G2 owner decision)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Skills execute resources and scripts; project-level skills come from untrusted repositories; the marketplace must be safe without a hosted service.

## Options considered

- A: trust every skill (rejected: code execution risk).
- B: curated signed Git registry + project-trust gating + sandbox (adopted).
- C: no marketplace (rejected by G2).

## Decision

Adopt B. Skills follow the Agent Skills folder format (SKILL.md, resources). Marketplace entries are signed and served from a curated Git registry; publisher, version, signature, and declared permissions are shown before install. Project-level skills require an explicit trust decision; skill directories are allowlisted; scripts run sandboxed and cannot exceed granted permissions; `allowed-tools` is advisory. No silent install or update.

## Fallback if the decision fails

If a signature cannot be verified, allow read-only inspection only; if the registry is offline, use cached signed entries.

## Consequences

Positive: safe discovery. Negative: signing and curation work. Follow-ups: registry schema; ADR-0019 at M8.

## References

- R04 (Agent Skills)
- G2 A-033
- REQ-013-01..02

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
