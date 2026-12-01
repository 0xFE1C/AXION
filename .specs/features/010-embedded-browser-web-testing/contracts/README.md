# Contracts - Feature 010 - Embedded browser and web testing

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- BrowserPort: navigate, act, inspect, screenshot, stream frames, input.
- Surface frame/input contract.
- Flow recorder/replayer.
- Secrets vault reference.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
