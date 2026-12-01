# ADR-0013 — iOS Control Path and Remote-Mac Transport

Status: **Accepted (G2 owner decision)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

simctl is the only documented primitive; Apple licensing forbids non-Apple hardware and redistribution; Windows/Linux users need shipped paths.

## Options considered

- A: macOS-only iOS (rejected: dead end on Windows/Linux).
- B: simctl on macOS + remote Mac over SSH in v1 + cloud MCP later (adopted).
- C: bundle Apple tooling (rejected: illegal).

## Decision

Adopt B. On macOS use xcrun simctl for list/boot/shutdown/install/launch/openurl/location/push/io; idb is optional for UI tree/remote work; XcodeBuildMCP (MIT) is an optional MCP surface. AXe (GPL-3.0) is never bundled or linked. Windows/Linux offer remote Mac over SSH in v1 and cloud device MCP after M7, plus the cross-platform Android/web path. Xcode installation is user-initiated; no Apple binary is redistributed.

## Fallback if the decision fails

If remote Mac or cloud is unavailable, guide setup and keep the cross-platform path; never declare iOS unsupported without the three shipped paths.

## Consequences

Positive: legal, shipped paths. Negative: remote latency and private-API fragility. Follow-ups: S-05; remove the fabricated cloud adapter in ios.rs.

## References

- R08 (iOS)
- REQ-012-01..05
- G2 A-034

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
