# Delivery Plan — What Will Be Built

Status: **Draft** (G3/G4) · Last updated: 2026-12-01
Machine-readable companion: [backlog.json](../backlog.json). Feature specs: [features/](../features/README.md).

Per-gate effort estimates are deliberately absent; dates are set at G4 after the research and spikes
fix the uncertainty. What is fixed here is **scope order, dependencies, and exit criteria**.

## 1. Gate timeline

| Gate | Deliverable | Status |
| --- | --- | --- |
| G0 | Research findings R01–R14, references, provider map, ADR-0001/0002 drafts | **In progress** |
| G1 | Constitution, product docs, 23 feature specs with ACs | Draft complete — awaiting owner review |
| G2 | Every `[NEEDS CLARIFICATION]` resolved or deferred | Draft — questions listed per spec |
| G3 | Architecture, data model, contracts, ADRs, spike briefs, test strategy, threat model | **Approved 2026-12-01** |
| G4 | Validated `backlog.json` tasks and milestone mapping | **Approved 2026-12-01** |
| G5 | Per-milestone demo and exit criteria | Not started — M0 awaits instruction |
| G6 | Release checklist, SBOM, signing, provider-green gate | Not started |

No production feature code starts before G3 approval.

## 2. Milestones, features, and exit criteria

| Milestone | Features | Exit criteria |
| --- | --- | --- |
| M0 Foundations | 001, 002, 003 | CI green on Windows/macOS/Linux; nine themes switch live; crash-recovery test passes; `cargo test` baseline recorded |
| M1 Chat core | 004, 009 | Chat with three providers; sessions persist across restarts; transcript renders streamed turns |
| M2 Agent and tools | 006, 008 | Agent edits a repo with approvals; undo restores state; kill switch stops work in ≤ 1 s |
| M3 Connectivity | 005, 007, 022, 024 (021 deferred by CR-002) | Every listed provider has one green level; fallback, diagnostics, manual capture, shim replay demonstrated; an MCP tool is used |
| M4 Degradation and sandbox | 023 (+ sandbox hardening of 008) | Network pull mid-turn queues and resolves; escape attempts in the suite are blocked |
| M5 Browser | 010 | Agent builds a page, tests five viewports, logs in through a recorded flow |
| M6 Android | 011 | On a host without virtualization, an app builds, installs, and is tapped by the agent |
| M7 iOS | 012 | M6 demo on a Mac and from Windows via remote Mac |
| M8 Workflows | 013, 014, 015 | A three-agent team ships a feature; a scheduled automation runs headless |
| M9 Documents and science | 016, 017 | Agent produces XLSX, PPTX, PDF, and a compiled paper with citations |
| M10 Intelligence and voice | 018, 019 | Symbol/call-graph queries within budget; local dictation works |
| M11 Release | 020 | Signed installers, verified update and rollback, every listed provider green, release checklist complete |

## 3. Dependency order

Feature dependencies (from `backlog.json`):

```
003 ─┬─> 004 ─┬─> 009 ─┬─> 010
     │        │        ├─> 011
     │        │        └─> 012
     │        ├─> 021 ─> 005 ─> 023
     │        ├─> 022
     │        ├─> 007 ─┬─> 010/011/012
     │        │        ├─> 013
     │        │        ├─> 016 ─> 017
     │        │        └─> 018
     │        ├─> 006 ─┬─> 007/014/015
     │        │        └─> 019
     │        └─> 008
001 ─> 002 ─> 009
001 ─> 019
020 depends on release-wide gates, not a single feature
```

Critical path to the first usable product: **003 → 004 → 009 → 006/008 → 007 → 005/021 → 023**.
Browser (010) and mobile (011/012) branch from the tool and session layers. Documents, code
intelligence, and voice branch later and do not block the connectivity milestone.

## 4. What each milestone ships

- **M0** — A bootable shell with the nine-theme design system, onboarding, storage skeleton, CI, and
  the first green test baseline. No AI yet.
- **M1** — A real chat product: provider adapters for keys, event-sourced sessions, virtualized
  transcript, composer, and dock.
- **M2** — The agent can act: loop, context, tools, permissions, checkpoints, diffs, and a kill
  switch.
- **M3** — Connectivity is real: MCP/ACP, Connection Center, the ladder with fallback and
  diagnostics, the shim, custom adapters, rotation, capability file, and health probes.
- **M4** — The app survives failure: turn queue, local-model continuation, offline tools, per-OS
  sandbox, egress allowlist, audit log.
- **M5–M7** — The agent can see and operate browser and devices, with fallbacks for constrained
  hosts and non-Apple platforms.
- **M8** — Skills, marketplace, agent teams, and automations turn AXION into a workflow tool.
- **M9–M10** — Documents, scientific writing, code intelligence, and voice complete the
  knowledge-worker surface.
- **M11** — Signed, updatable, documented, provider-green release.

## 5. Work selection algorithm (for the implementing AI)

1. Pick the lowest milestone that is not complete.
2. Within it, pick the feature with all dependencies satisfied (see `backlog.json`).
3. Within it, pick the lowest-numbered `PENDING` task in `tasks.md`.
4. Confirm the gate before that task is approved; if not, work only on the gate deliverable.
5. Implement test-first, then preferred path, fallback, integration, and evidence.
6. Update `backlog.json` status/evidence and commit with the task ID.

Blocked work follows the AGENTS.md blocked-report format and never ends at "not supported".

## 6. Definition of done

- **Milestone:** demo script executed on Windows, macOS, and Linux; exit criteria met; evidence
  recorded; G5 report approved.
- **Feature:** all ACs pass; threat-model items closed; user docs written; budgets measured.
- **Task:** code, tests, docs, traceability; fmt/clippy clean; AC evidence attached.

## 7. Current next actions

1. Finish Phase 0 Batch A (consolidate R01–R04, refresh sources) and close R05 primary docs.
2. M0: record the `cargo test` baseline and run fmt/clippy (deferred during SDD authoring by owner).
3. Ratify ADR-0001 and A-019 at G0; publish the G0 Gate Report.
4. Review the 23 specs at G1; resolve `[NEEDS CLARIFICATION]` at G2.
5. Finalize architecture, ADRs, and spike briefs at G3; then generate executable tasks at G4.
