# Contracts - Feature 005 - Account connections and subscription modes

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- AuthResolver: credential for (provider, account, level).
- LevelProbe: run diagnostics.
- CredentialStore (keychain).
- Capability-file schema with signature and offline fallback.
- Disclosure record.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
