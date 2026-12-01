# ADR-0020 — Secrets Vault for Test Credentials

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Browser and device flow tests need credentials the agent can reference but must not read or log.

## Options considered

- A: plaintext test credentials in config (rejected: leaks).
- B: OS keychain entries referenced by name, scoped retrieval, mock in tests (adopted).
- C: environment variables (rejected: visible to child processes/logs).

## Decision

Adopt B. Test credentials live in the OS keychain under a dedicated service; the agent references a name (for example `test/login/user`) and the executor injects the value only into the target action. Values never enter transcripts, logs, screenshots, or redb. The user can list names, rotate, and revoke. Contract tests use a mock vault.

## Fallback if the decision fails

If the keychain is unavailable, refuse to persist the secret and require manual entry per run with a visible warning.

## Consequences

Positive: tests without leakage. Negative: keychain dependency for flows. Follow-ups: vault API; threat-model tests.

## References

- Constitution Art. III.4
- REQ-010-04, 005-10
- seed 5.4 accounts (no secrets)

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
