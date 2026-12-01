# Contracts - Feature 008 - Permissions, sandbox, and kill switch

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- PermissionEngine: evaluate(tool, args, scope).
- Sandbox: run(command, policy).
- KillSwitch: stop_all() -> report.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
