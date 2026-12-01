# Contracts - Feature 009 - Session workspace UI

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- Transcript model with paged rows.
- Composer context resolver.
- Dock state persistence.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
