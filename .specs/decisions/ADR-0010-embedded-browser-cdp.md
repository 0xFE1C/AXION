# ADR-0010 — Embedded Browser Approach

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

The spec needs a controllable browser with frames, input, accessibility, logs, and device emulation; the current compositor defaults to Wry while cdp.rs assumes CDP.

## Options considered

- A: Wry primary (rejected: no CDP, loses diagnostics/picker/AX).
- B: managed Chromium via CDP primary with installed-browser fallback (adopted).
- C: CEF or Servo (rejected: build cost and no CDP parity).

## Decision

Adopt B. Download Chrome for Testing with consent into a per-workspace profile; drive it with chromiumoxide 0.9.1 over CDP (Page.startScreencast, Input.*, Accessibility.getFullAXTree, Emulation.*, Target.*, Storage.*). Frames stream into the existing latest-frame-wins BrowserRgbaFrame contract behind SurfacePort. Wry remains a fallback for embedding without CDP tools, clearly labeled. One profile per workspace; click-to-takeover; bot challenges open in the system browser.

## Fallback if the decision fails

If managed Chromium cannot be downloaded or launched, use installed Chrome/Edge/Chromium; if none exists, show install guidance and an issue link.

## Consequences

Positive: full agent control. Negative: download size, fingerprintability, version pinning. Follow-ups: S-02/S-03, ADR-0011, capability file for browser pins.

## References

- R06 (CDP/chromiumoxide)
- REQ-010-01..08
- seed S-02/S-03

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
