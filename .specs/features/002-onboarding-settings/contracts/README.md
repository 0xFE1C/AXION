# Contracts - Feature 002 - Onboarding and settings

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- OnboardingService: resume, complete, test provider, export settings.
- Runtime consent record with checksum and license.
- Hardware capability probe.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
