# ADR-0025 — Turn Queue and Degradation Policy

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

All levels and accounts can fail; turns must never be silently dropped; local models and offline tools must keep the session alive.

## Options considered

- A: fail the turn (rejected: violates no-dead-end).
- B: preserve/queue with backoff, local continuation, and visible banner (adopted).
- C: auto-retry without queue (rejected: duplicates and lost turns).

## Decision

Adopt B. When every level and account fails, the turn is persisted in turn_queue and the session offers a local-model continuation (Ollama) if configured. Queued turns retry with backoff when connectivity returns and notify the user of the resolution. Switching level, account, or provider preserves transcript, tool history, and checkpoints; lossy conversions are marked. Offline mode keeps file, document, git, and terminal tools functional. Degradation is always visible: what failed, what runs instead, and retry.

## Fallback if the decision fails

If no local model exists, keep the queue and notify with setup guidance; never drop the turn.

## Consequences

Positive: continuity and honesty. Negative: queue storage and duplicate-suppression logic. Follow-ups: S-11; ADR-0025 at M4.

## References

- REQ-023-01..04
- seed 6.9

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
