# Contracts - Feature 020 - Packaging, updates, and telemetry

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- Packager.
- Updater with signature verification and rollback.
- Telemetry client (off by default).

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
