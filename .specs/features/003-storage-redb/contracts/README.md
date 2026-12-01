# Contracts - Feature 003 - Storage (redb)

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- StorePort: append event, read views, search, export/import, backup/restore.
- Event schema with schema-version tag.
- Artifact content-addressed store.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
