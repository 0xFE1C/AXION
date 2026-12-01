# ADR-0005 — redb Schema and Search Index

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

redb 2.6.4 is pinned but upstream is 5.0.0 with key-encoding and format changes; search must be <200 ms at 100k messages; blobs need content addressing.

## Options considered

- A: keep redb 2.6 forever (rejected: misses fixes and multiprocess reads).
- B: redb with a versioned schema, a staged 2.6->5.x upgrade, tantivy behind a port (adopted).
- C: replace redb with SQLite (rejected: constraint 1.4.1 requires redb for app data).

## Decision

Adopt B. One writer actor, concurrent readers. Big-endian composite keys; values carry a schema-version tag; blobs are BLAKE3 content-addressed files indexed in redb. Tables follow seed 5.4. Search uses tantivy behind SearchPort with a linear-scan fallback. Every migration creates a backup first; the 2.6->5.x upgrade runs Database::upgrade() with key-encoding fixtures.

## Fallback if the decision fails

If the search index is stale or corrupt, fall back to linear scan and rebuild; if a migration fails, restore the backup and keep the old database read-only.

## Consequences

Positive: durable, fast, future-proof storage. Negative: upgrade and index maintenance costs. Follow-ups: S-07, 100k-message search fixture, encryption decision.

## References

- R10 (redb/tantivy)
- seed REQ-003-01..05, 5.4

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
