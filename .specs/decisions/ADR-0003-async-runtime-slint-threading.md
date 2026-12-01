# ADR-0003 — Async Runtime and Slint Threading Model

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Slint owns the main-thread event loop; tokio must run off-thread; ModelRc is not Send; R05 documents that the Slint runtime cannot drive Tokio futures.

## Options considered

- A: run a current-thread Tokio runtime on the UI thread (rejected: blocks the UI and is unsupported by Slint docs).
- B: a multi-thread Tokio runtime off-thread, with UI mutations only through invoke_from_event_loop/spawn_local (adopted).
- C: one OS thread per adapter with channels (rejected: more processes, harder cancellation).

## Decision

Adopt B. Slint stays on the main thread; a multi-thread Tokio runtime runs off-thread. Cross-thread UI updates use weak handles and invoke_from_event_loop (or spawn_local for UI-side futures); model updates batch at <= 60 Hz; the UI thread never blocks. async_compat::Compat is allowed where a Tokio future must meet the Slint executor.

## Fallback if the decision fails

If a component cannot meet the bridge, move the work to a dedicated service thread and communicate through bounded channels; never block the UI thread.

## Consequences

Positive: responsive UI, testable headless harness. Negative: more bridge code and cancellation plumbing. Follow-ups: S-01 measures streaming and scrolling.

## References

- R05 (Slint threading)
- seed section 5.3
- Slint docs: invoke_from_event_loop, spawn_local, ModelRc

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
