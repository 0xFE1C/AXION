# AXION SDD — Index (start here)

This folder is the **single authoritative reference** for any human or AI that builds AXION. It
states both **what to build** (specs) and **what will be built** (plan, roadmap, backlog), in an
order that must be respected: research → spec → plan → tasks → code → evidence → release.

Owner directive recorded 2026-12-01: documentation and identifiers are in English; conversation
with the owner is in Indonesian. A coding agent reading this folder for the first time should read
the documents in the order below and stop at the first gate that is not approved.

## Read order

| # | Document | What it gives you |
| --- | --- | --- |
| 1 | [../AGENTS.md](../AGENTS.md) | Operating rules, commands, repo map, blocked-report format |
| 2 | [constitution.md](constitution.md) | Permanent rules (Articles I–VIII) — never violate |
| 3 | [product/seed-package.md](product/seed-package.md) | Governing product + process specification |
| 4 | [assumptions.md](assumptions.md) | Accepted decisions and open assumptions (A-001 …) |
| 5 | [research/research-plan.md](research/research-plan.md) | Phase 0 coverage and current status |
| 6 | [research/provider-compliance.md](research/provider-compliance.md) | The ladder map for every provider |
| 7 | [product/vision.md](product/vision.md), [personas.md](product/personas.md), [glossary.md](product/glossary.md) | Product context and terms |
| 8 | [product/roadmap.md](product/roadmap.md) | Milestones M0–M11 and their exit criteria |
| 9 | [plan/architecture.md](plan/architecture.md) | How the system is built (crates, ports, threading, storage) |
| 10 | [plan/delivery-plan.md](plan/delivery-plan.md) | "What will be built": gate timeline and per-milestone scope |
| 11 | [features/README.md](features/README.md) | Feature catalog 001–023 and their status |
| 12 | [features/NNN-*/spec.md](features/README.md) | Per-feature WHAT and WHY, with requirements and acceptance criteria |
| 13 | [backlog.json](backlog.json) | Machine-readable task contract with dependencies and gates |
| 14 | [quality/](quality/) | Test strategy, threat model, traceability, release checklist |
| 15 | [process/playbook.md](process/playbook.md) | How to execute one task, one gate, one release |

## Gates (stop at each until approved)

G0 Research → G1 Constitution + Product + Specs → G2 Clarify → G3 Architecture + Plan + ADRs +
Spikes → G4 Tasks → G5 per Milestone → G6 Release. See
[process/playbook.md](process/playbook.md) §3.

## Status (live)

| Gate | State | Evidence |
| --- | --- | --- |
| G0 Research | **Approved 2026-12-01** | Findings R00–R14; [G0 report](quality/g0-report.md); owner decisions recorded |
| G1 Spec | **Approved for all 23 features (2026-12-01)** | [batch 1](quality/g1-review-001-009.md) · [batch 2](quality/g1-review-010-023.md) |
| G2 Clarify | **Approved 2026-12-01** | [G2 report](quality/g2-report.md) |
| G3 Plan | **Approved 2026-12-01** | [G3 report](quality/g3-report.md), [architecture](plan/architecture.md), [data model](plan/data-model.md), [contracts](plan/contracts.md), [ADRs](decisions/README.md), [spikes](plan/spikes/README.md) |
| G4 Tasks | **Approved 2026-12-01** | [G4 report](quality/g4-report.md), [milestones](plan/milestones.md), [traceability](quality/traceability.md) |
| G5 Implementation | **Not started** — M0 awaits owner instruction (A-041) | [milestones](plan/milestones.md) |

**No production code starts before G3 approval.** The existing code is a baseline to be audited and
refactored under ADR-0002, not a justification to skip gates.

**The SDD document set is complete through G4 (2026-12-01). M0 is not started; it begins only on an explicit owner instruction.**

**CR-002/ADR-0026 approved (2026-12-01):** cookie/localStorage/storageState capture and browser web transport are removed permanently; feature 021 is a tombstone; L6/L7 no longer exist.

**CR-001 approved (2026-12-01):** feature 024 adds per-provider connection playbooks, including Kimi and Z.ai. Z.ai web is an owner-enabled unofficial level with disclosure, default off; the GLM API is the clean path.


## Rules that apply to every document here

- Specs state WHAT and WHY; plans state HOW. A plan never silently changes a spec.
- Every requirement is EARS, has a priority (MUST/SHOULD/MAY), and at least one measurable AC.
- Every feature spec has a **Path when blocked** section (seed §2.4).
- Any "unavailable" claim uses the blocked-report format (AGENTS.md).
- Cross-platform: Windows, macOS, and Linux are first-class; platform limits ship a workaround.
