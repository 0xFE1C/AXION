# ADR-0011 — Remote Surface Abstraction and Frame Transport

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Browser, Android, and iOS views share the same needs: frames in, input out, with latency and safety guarantees.

## Options considered

- A: separate frame paths per feature (rejected: duplicated bugs).
- B: one SurfacePort with RGBA frames, input events, and takeover state (adopted).
- C: native child windows only (rejected: no control/AX, inconsistent UX).

## Decision

Adopt B. SurfacePort exposes frame updates (RGBA8, latest-frame-wins), input (mouse, keyboard, touch, wheel, IME), resize, and takeover. Frames use shared pixel buffers; UI model updates batch at <= 60 Hz; adapters lower resolution/fps under pressure. Browser uses CDP screencast; Android uses emulator gRPC primary and scrcpy fallback; iOS uses simctl screenshots/video with the chosen input mechanism. Every surface shows an AI-controlling indicator and supports click-to-takeover.

## Fallback if the decision fails

If streaming fails, fall back to screenshot polling (slower) and state the limitation; if input injection fails, hand over a manual control path.

## Consequences

Positive: one contract, consistent UX. Negative: S-03 may force GPU texture sharing. Follow-ups: S-03 performance; ADR-0012/0013 adapters.

## References

- R06/R07/R08
- REQ-010-06, 011-04, 012-02
- seed 5.3

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
