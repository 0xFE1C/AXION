# ADR-0022 — Multi-Account Rotation and Quota Policy

Status: **Accepted (G2 owner decision)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Multiple accounts reduce quota failures but raise ban risk; G2 chose hard-quota-only rotation.

## Options considered

- A: rotate on any 429 (rejected by G2: ban risk).
- B: rotate only on hard quota exhaustion, at least 2 accounts, max 5 provisional (adopted).
- C: single account only (rejected: no continuity).

## Decision

Adopt B. Accounts are per provider, at least 2 supported and at most 5 provisionally. Rotation triggers only when an account reports hard quota exhaustion; transient 429 rate limits are retried with backoff, not rotated. Per-session account pinning and a visible serving-account indicator are mandatory. Every rotation is audited with the reason. Disclosure explains quota sharing and restriction risk.

## Fallback if the decision fails

If rotation fails or no healthy account exists, pin the healthy account if any, queue the turn, and offer local-model continuation.

## Consequences

Positive: lower ban risk. Negative: some 429 turns fail instead of switching. Follow-ups: rotation tests; quota fixtures.

## References

- R03
- G2 A-030
- REQ-005-07

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
