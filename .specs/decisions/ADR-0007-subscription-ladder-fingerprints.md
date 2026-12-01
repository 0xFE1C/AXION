# ADR-0007 — Subscription Ladder, Credential Reuse, and Fingerprint Registry

Status: **Accepted (G0/G2; amended by ADR-0026: L6/L7 removed)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Every listed provider must have at least one working level; compliance is shown, not used to block a level; credential reuse must not break the source app.

## Options considered

- A: official OAuth only (rejected: dead ends and removals).
- B: the eight-level ladder with a signed capability file and disclosure (adopted).
- C: API keys only (rejected: violates the subscription promise).

## Decision

Adopt B. AuthResolver returns a credential for (provider, account, level). Levels L0-L5 and setup-token paths are implemented per provider; L6/L7 are not shipped in v1 (CR-002/A-049); status labels are shown. Cookie/localStorage/storageState capture and browser web transport are excluded. OpenAI uses SIWC dynamic registration; Anthropic presents all levels equally with mandatory disclosure (G0); Gemini consumer login is removed, so API-key/ACP paths are used; Copilot is wrapped in a process boundary. Fingerprints are versioned and updatable by the signed capability file; tokens live only in the keychain. Provider CLIs used at L3 are managed runtimes: downloaded with consent, pinned by version and checksum, isolated, and updated independently. A CLI binary is shipped inside an installer only where the provider license explicitly permits redistribution; otherwise AXION downloads it on consent or detects an installed copy.

## Fallback if the decision fails

If a level fails, diagnose and fall back to the next healthy level; if all fail, queue the turn and offer local-model continuation (ADR-0025). Manual capture (L2) is the universal floor.

## Consequences

Positive: no dead ends; owner-controlled risk. Negative: maintenance of fingerprints and ToS changes. Follow-ups: S-09, capability-file signing (ADR-0021), rotation (ADR-0022).

## References

- R03 (subscription connectivity)
- provider-compliance.md
- G0 A-024, G2 A-030

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
