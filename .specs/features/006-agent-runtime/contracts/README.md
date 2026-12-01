# Contracts - Feature 006 - Agent runtime

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- AgentLoop: run(session, input) -> events; cancel().
- ContextManager: count, compact, resolve mentions.
- CheckpointStore.
- BudgetGuard.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
