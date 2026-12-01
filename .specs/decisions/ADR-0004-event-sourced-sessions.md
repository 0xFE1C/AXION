# ADR-0004 — Event-Sourced Session Model

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Sessions must survive forced kills, replay deterministically, and support undo/fork without rebuilding history.

## Options considered

- A: mutable session rows only (rejected: lossy recovery, no audit trail).
- B: append-only event log with materialized views (adopted).
- C: event log without projections (rejected: slow reads and UI coupling).

## Decision

Adopt B. Events are append-only with ULID ids, session id, sequence, kind, schema version, timestamp, and payload. UI state is a projection (message_views). Checkpoints are derived artifacts covering workspace changes; deterministic replay uses recorded provider fixtures and a mock provider.

## Fallback if the decision fails

If a projection is corrupt, rebuild it from the log; if the log segment is corrupt, quarantine it, rebuild views, and surface a recovery report. JSON export/import remains the escape hatch.

## Consequences

Positive: crash recovery, replay, auditability. Negative: storage growth and projection maintenance. Follow-ups: S-07 crash recovery; ADR-0005 schema.

## References

- R01 (Codex/OpenCode harness)
- R10 (redb)
- seed 4.4 REQ-003-02, 5.4

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
