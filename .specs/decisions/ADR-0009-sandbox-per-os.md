# ADR-0009 — Sandbox Strategy per OS

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Shell and file tools need OS confinement; guarantees differ sharply by platform; the current kill switch only flips a flag.

## Options considered

- A: no sandbox (rejected: violates Article III.3).
- B: native per-OS confinement with a capability probe and explicit tiers (adopted).
- C: containerize everything (rejected: heavy, poor desktop integration).

## Decision

Adopt B. Linux: Landlock (fs + TCP/UDP, kernel >= 6.7 for TCP) plus seccomp; below kernel 5.13 no unattended sandbox. macOS: App Sandbox for a signed helper; Seatbelt only as best effort, never promised. Windows: AppContainer + restricted token + job object; job objects provide tree kill. A capability probe returns enforced/partial/unavailable and drives the UI text. The kill switch terminates process trees via job objects, cgroups/process groups, or signal groups and measures termination, not a flag write. Egress allowlist applies to sandboxed tools.

## Fallback if the decision fails

If no confinement exists, refuse unattended runs and require explicit Full Access with a plain-language warning and an issue link.

## Consequences

Positive: honest, testable guarantees. Negative: weaker macOS story; per-OS test matrix. Follow-ups: S-06 escape suite; threat model.

## References

- R09 (Landlock/seccomp/AppContainer/job objects)
- REQ-008-01..04
- seed 1.10

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
