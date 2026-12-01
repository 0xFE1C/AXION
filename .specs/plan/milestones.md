# Milestone Plan (G4)

Status: **Draft for G4 approval** · Generated from `backlog.json` on 2026-12-01.

Every feature is mapped to one milestone; every task belongs to a feature; dependencies never point to a later milestone.

| Milestone | Features | Tasks | REQ | AC | Exit criteria |
| --- | --- | --- | --- | --- | --- |
| M0 Foundations | 001, 002, 003 | 15 | 15 | 20 | CI green on 3 OSs; themes switch live; crash-recovery test passes |
| M1 Chat core | 004, 009 | 10 | 9 | 15 | Chat with three providers; sessions persist across restarts |
| M2 Agent and tools | 006, 008 | 10 | 9 | 12 | Agent edits a repo with approvals; undo restores state |
| M3 Connectivity | 005, 007, 021, 022 | 20 | 23 | 33 | Every listed provider has one green level; fallback, diagnostics, manual capture, shim replay demonstrated; MCP tool used |
| M4 Degradation and sandbox | 023 | 5 | 4 | 5 | Network pull mid-turn queues and resolves; escape attempts blocked |
| M5 Browser | 010 | 5 | 8 | 9 | Agent builds a page, tests five viewports, logs in through a recorded flow |
| M6 Android | 011 | 5 | 8 | 9 | On a host without virtualization, an app builds, installs, and is tapped by the agent |
| M7 iOS | 012 | 5 | 5 | 6 | Same demo as M6 on a Mac and from Windows via remote Mac |
| M8 Workflows | 013, 014, 015 | 15 | 7 | 10 | A three-agent team ships a feature; a scheduled automation runs headless |
| M9 Documents and science | 016, 017 | 10 | 4 | 6 | Agent produces XLSX, PPTX, PDF, and a compiled paper with citations |
| M10 Intelligence and voice | 018, 019 | 10 | 3 | 5 | Symbol/call-graph queries within budget; local dictation works |
| M11 Release | 020 | 5 | 2 | 3 | Signed installers, update/rollback verified, every listed provider green, checklist complete |

## M0 — Foundations

**Scope:** Workspace, CI, tokens/themes, storage skeleton, spikes S-01/S-07/S-08

**Exit:** CI green on 3 OSs; themes switch live; crash-recovery test passes

- **001 App shell and design system** — deps: none; tasks: TASK-001-01, TASK-001-02, TASK-001-03, TASK-001-04, TASK-001-05
- **002 Onboarding and settings** — deps: 001; tasks: TASK-002-01, TASK-002-02, TASK-002-03, TASK-002-04, TASK-002-05
- **003 Storage (redb)** — deps: none; tasks: TASK-003-01, TASK-003-02, TASK-003-03, TASK-003-04, TASK-003-05

## M1 — Chat core

**Scope:** Provider gateway (API keys), sessions, transcript UI, keychain, onboarding

**Exit:** Chat with three providers; sessions persist across restarts

- **004 Provider gateway** — deps: 003; tasks: TASK-004-01, TASK-004-02, TASK-004-03, TASK-004-04, TASK-004-05
- **009 Session workspace UI** — deps: 001, 003, 004; tasks: TASK-009-01, TASK-009-02, TASK-009-03, TASK-009-04, TASK-009-05

## M2 — Agent and tools

**Scope:** Agent loop, fs/shell/git tools, permissions, checkpoints, diff view, kill switch v1

**Exit:** Agent edits a repo with approvals; undo restores state

- **006 Agent runtime** — deps: 003, 004, 008; tasks: TASK-006-01, TASK-006-02, TASK-006-03, TASK-006-04, TASK-006-05
- **008 Permissions, sandbox, and kill switch** — deps: none; tasks: TASK-008-01, TASK-008-02, TASK-008-03, TASK-008-04, TASK-008-05

## M3 — Connectivity

**Scope:** MCP/ACP, Connection Center, L0-L7, shim, custom adapters, rotation, capability file, probes

**Exit:** Every listed provider has one green level; fallback, diagnostics, manual capture, shim replay demonstrated; MCP tool used

- **005 Account connections and subscription modes** — deps: 004, 021; tasks: TASK-005-01, TASK-005-02, TASK-005-03, TASK-005-04, TASK-005-05
- **007 Tool registry, MCP, and ACP** — deps: 006, 008; tasks: TASK-007-01, TASK-007-02, TASK-007-03, TASK-007-04, TASK-007-05
- **021 Connectivity shim** — deps: 004; tasks: TASK-021-01, TASK-021-02, TASK-021-03, TASK-021-04, TASK-021-05
- **022 Custom adapters** — deps: 004; tasks: TASK-022-01, TASK-022-02, TASK-022-03, TASK-022-04, TASK-022-05

## M4 — Degradation and sandbox

**Scope:** Turn queue, local-model continuation, offline mode, per-OS sandbox, egress allowlist, audit log

**Exit:** Network pull mid-turn queues and resolves; escape attempts blocked

- **023 Degradation and continuity** — deps: 004, 005, 006; tasks: TASK-023-01, TASK-023-02, TASK-023-03, TASK-023-04, TASK-023-05

## M5 — Browser

**Scope:** Chromium manager, CDP tools, dock view, responsive matrix, flow recording, installed-browser fallback

**Exit:** Agent builds a page, tests five viewports, logs in through a recorded flow

- **010 Embedded browser and web testing** — deps: 007, 008, 009; tasks: TASK-010-01, TASK-010-02, TASK-010-03, TASK-010-04, TASK-010-05

## M6 — Android

**Scope:** Runtime manager, AVDs, emulator view, tools, framework flows, software/physical paths

**Exit:** On a host without virtualization, an app builds, installs, and is tapped by the agent

- **011 Android runtime (no Android Studio)** — deps: 007, 008, 009; tasks: TASK-011-01, TASK-011-02, TASK-011-03, TASK-011-04, TASK-011-05

## M7 — iOS

**Scope:** simctl on macOS, remote-Mac SSH, cloud-device MCP, framework fallback

**Exit:** Same demo as M6 on a Mac and from Windows via remote Mac

- **012 iOS runtime** — deps: 007, 008, 009; tasks: TASK-012-01, TASK-012-02, TASK-012-03, TASK-012-04, TASK-012-05

## M8 — Workflows

**Scope:** Skills, marketplace, agent teams, automations

**Exit:** A three-agent team ships a feature; a scheduled automation runs headless

- **013 Skills and marketplace** — deps: 007; tasks: TASK-013-01, TASK-013-02, TASK-013-03, TASK-013-04, TASK-013-05
- **014 Agent teams** — deps: 006, 008; tasks: TASK-014-01, TASK-014-02, TASK-014-03, TASK-014-04, TASK-014-05
- **015 Automations** — deps: 006, 008; tasks: TASK-015-01, TASK-015-02, TASK-015-03, TASK-015-04, TASK-015-05

## M9 — Documents and science

**Scope:** Office, Typst, LaTeX with Typst fallback

**Exit:** Agent produces XLSX, PPTX, PDF, and a compiled paper with citations

- **016 Office and documents** — deps: 007, 008; tasks: TASK-016-01, TASK-016-02, TASK-016-03, TASK-016-04, TASK-016-05
- **017 Scientific writing** — deps: 016; tasks: TASK-017-01, TASK-017-02, TASK-017-03, TASK-017-04, TASK-017-05

## M10 — Intelligence and voice

**Scope:** Code intelligence, voice input

**Exit:** Symbol/call-graph queries within budget; local dictation works

- **018 Code intelligence** — deps: 007; tasks: TASK-018-01, TASK-018-02, TASK-018-03, TASK-018-04, TASK-018-05
- **019 Voice input** — deps: 001, 006; tasks: TASK-019-01, TASK-019-02, TASK-019-03, TASK-019-04, TASK-019-05

## M11 — Release

**Scope:** Hardening, packaging, updater, docs, beta

**Exit:** Signed installers, update/rollback verified, every listed provider green, checklist complete

- **020 Packaging, updates, and telemetry** — deps: none; tasks: TASK-020-01, TASK-020-02, TASK-020-03, TASK-020-04, TASK-020-05

## Task granularity note

Each feature currently has five phase tasks (contracts/tests, preferred path, fallback, integration, evidence). They are milestone-level umbrellas; the implementing agent splits them into PR-sized tasks while keeping the REQ/AC trace. The verify command is `cargo test --workspace` until the feature test names are added at implementation.
