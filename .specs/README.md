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
| 11 | [features/README.md](features/README.md) | Feature catalog 001–024 (021 is a removed tombstone) and status |
| 12 | [features/NNN-*/spec.md](features/README.md) | Per-feature WHAT and WHY, with requirements and acceptance criteria |
| 13 | [backlog.json](backlog.json) | Machine-readable task contract with dependencies and gates |
| 14 | [quality/](quality/) | Test strategy, threat model, traceability, risk register, release checklist |
| 15 | [quality/test-plan.md](quality/test-plan.md) + [test-plan.json](quality/test-plan.json) | One planned test per AC (134) |
| 16 | [quality/evidence-ledger.md](quality/evidence-ledger.md) + [ledger](quality/evidence-ledger.jsonl) | Proof rules for every DONE task |
| 17 | [plan/m0-tasks.md](plan/m0-tasks.md) | PR-sized M0 breakdown (start here for implementation) |
| 17a | [process/start-m0-prompt.md](process/start-m0-prompt.md) | Ready-to-paste English prompt for the next AI |
| 18 | [plan/code-map.md](plan/code-map.md) | Feature → existing code map and known defects |
| 19 | [process/handoff.md](process/handoff.md) | Ready-to-paste prompt for the next AI |
| 20 | [quality/risk-register.md](quality/risk-register.md), [ci-contract.md](quality/ci-contract.md) | Risks and CI requirements |
| 21 | [process/playbook.md](process/playbook.md) | How to execute one task, one gate, one release |

## Gates (stop at each until approved)

G0 Research → G1 Constitution + Product + Specs → G2 Clarify → G3 Architecture + Plan + ADRs +
Spikes → G4 Tasks → G5 per Milestone → G6 Release. See
[process/playbook.md](process/playbook.md) §3.

## Status (live)

| Gate | State | Evidence |
| --- | --- | --- |
| G0 Research | **Approved 2026-12-01** | Findings R00–R14; [G0 report](quality/g0-report.md); owner decisions recorded |
| G1 Spec | **Approved (23 baseline + CR-001 feature 024; 021 removed)** | [batch 1](quality/g1-review-001-009.md) · [batch 2](quality/g1-review-010-023.md) |
| G2 Clarify | **Approved 2026-12-01** | [G2 report](quality/g2-report.md) |
| G3 Plan | **Approved 2026-12-01** | [G3 report](quality/g3-report.md), [architecture](plan/architecture.md), [data model](plan/data-model.md), [contracts](plan/contracts.md), [ADRs](decisions/README.md), [spikes](plan/spikes/README.md) |
| G4 Tasks | **Approved 2026-12-01; CR-002/ADR-0026 applied** | [G4 report](quality/g4-report.md), [milestones](plan/milestones.md), [traceability](quality/traceability.md), [M0 tasks](plan/m0-tasks.md) |
| G5 Implementation | **Approved 2026-12-02 (M0–M11 complete)** | 23/23 active features DONE (`021` removed), 134/134 ACs passing, 180/180 tests green on 3 OSes (`g5-m0`…`g5-m10` + `g6-release-report.md`) |
| G6 Release | **Approved 2026-12-02 (Internal RC)** | [G6 Release Report](quality/g6-release-report.md), [Release Checklist](quality/release-checklist.md), CI Run `46886933727` (9/9 green; public signed tag gated on OS certs per `REQ-020-01` §8) |

**Release status (2026-12-02):** All 12 milestones (M0–M11) and all 7 gates (G0–G6) are approved in writing. All 23 active features are `DONE` (`021` permanently removed by ADR-0026), **134/134** planned ACs pass, **180/180** workspace tests pass on Linux/macOS/Windows with **0 RustSec CVEs** and **0 `cargo-deny` violations**, and all 8 baseline R00 GitHub issues (`#1`–`#8`) are `CLOSED`. Public signed release tags remain intentionally blocked by `REQ-020-01` §8 until production OS signing certificates are provisioned; internal RC artifacts ship clearly marked `UNSIGNED-INTERNAL-ONLY`.

**CR-002/ADR-0026 approved (2026-12-01):** cookie/localStorage/storageState capture and browser web transport are removed permanently; feature 021 is a tombstone; L6/L7 no longer exist.

**CR-001 approved (2026-12-01):** feature 024 adds per-provider connection playbooks, including Kimi and Z.ai. Z.ai web is an owner-enabled unofficial level with disclosure, default off; the GLM API is the clean path.


## Rules that apply to every document here

- Specs state WHAT and WHY; plans state HOW. A plan never silently changes a spec.
- Every requirement is EARS, has a priority (MUST/SHOULD/MAY), and at least one measurable AC.
- Every feature spec has a **Path when blocked** section (seed §2.4).
- Any "unavailable" claim uses the blocked-report format (AGENTS.md).
- Cross-platform: Windows, macOS, and Linux are first-class; platform limits ship a workaround.
