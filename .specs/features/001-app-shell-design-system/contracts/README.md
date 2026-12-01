# Contracts - Feature 001 - App shell and design system

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- Slint theme-token global.
- UiCommand: switch theme, open palette, run action.
- Disabled-reason registry keyed by control id.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
