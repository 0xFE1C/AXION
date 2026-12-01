# Contracts - Feature 022 - Custom adapters

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- AdapterEngine: validate, run, export/import.
- Template evaluator.
- LiveTest.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
