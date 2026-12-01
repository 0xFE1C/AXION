# Contracts - Feature 021 - Connectivity shim

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- ShimServer: loopback endpoints, bearer auth.
- RuleEngine: load/validate/apply.
- CookieJar (keychain-backed).
- ChallengeDetector.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
