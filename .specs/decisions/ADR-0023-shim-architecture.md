# ADR-0023 — Shim Architecture, Rule Format, and Threat Model

Status: **Deferred (CR-002, 2026-12-01)** — not shipped in v1; cookie-web capture excluded (A-049)

## Context and decision drivers

A cookie-authenticated web surface can be exposed as an OpenAI-compatible endpoint, but only loopback, data-driven, and challenge-aware.

## Options considered

- A: public proxy service (rejected: security and ToS).
- B: loopback-only shim with per-run bearer and signed rule data (adopted).
- C: browser automation only (rejected: slowest, but remains L7).

## Decision

Adopt B. The shim binds loopback on an ephemeral port and requires a per-run bearer from the gateway. Cookies persist per account in a keychain-backed store; CSRF and origin headers are handled explicitly; SSE is re-framed into the normalized event model with bounded buffering and keep-alive. Rules (endpoints, selectors, header templates, transforms) are data delivered by the capability file; invalid rules fall back to the last good set. On a bot challenge, stop, show an 'open browser and solve' action, and resume; no automated bypass.

## Fallback if the decision fails

If rules or cookies fail, stop the shim run and show diagnostics; if a challenge cannot be solved, keep the turn queued.

## Consequences

Positive: a working path for API-less providers. Negative: threat surface and ToS risk. Follow-ups: S-10; rule schema; loopback auth tests.

## References

- R14 (shims)
- REQ-021-01..04
- seed ADR-0023

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
