# Contracts - Feature 004 - Provider gateway

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- ProviderPort: stream(request) -> events.
- Canonical event enum.
- Capability descriptor.
- Usage/cost record.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
