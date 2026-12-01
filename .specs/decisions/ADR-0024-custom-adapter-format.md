# ADR-0024 — Custom Adapter Format and Template Engine

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Users must be able to wire a provider when a built-in adapter breaks, without executing arbitrary code.

## Options considered

- A: user scripts (rejected: code execution and secrets).
- B: declarative JSON adapter with bounded transforms and live test (adopted).
- C: no custom adapters (rejected: dead end).

## Decision

Adopt B. An adapter declares base URL, method, headers template, body transform, response mapping, and streaming extraction. Transforms are declarative (field mapping, JSONPath-like selection, string interpolation) with bounded evaluation and timeouts; no code execution. Adapters are versioned, exportable/importable as JSON without secrets, and testable with a live streaming turn. 'Wire it yourself' prefills the last known good template when a built-in breaks.

## Fallback if the decision fails

If the live test fails, show the failing step and keep the previous adapter; if a transform is unsupported, degrade to passthrough with a visible warning.

## Consequences

Positive: user independence. Negative: template complexity and support load. Follow-ups: schema and evaluator tests; ADR-0024 at M3.

## References

- REQ-022-01..03
- R02/R14

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
