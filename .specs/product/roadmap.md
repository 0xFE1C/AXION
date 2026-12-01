# Roadmap

Status: Draft (seed Part 7) · Feature specs are drafted for all 23 features; implementation has not
started. Milestone dates are set at G4. Each milestone ends at its own G5 gate.

| Milestone | Focus | Exit criteria | Status |
| --- | --- | --- | --- |
| M0 Foundations | Workspace, CI, tokens/themes, storage skeleton, spikes S-01/S-07/S-08 | CI green on 3 OSes; themes switch live; crash-recovery test passes | Not started |
| M1 Chat core | Provider gateway (API keys), sessions, transcript UI, keychain, onboarding | Chat with three providers; sessions persist across restarts | Not started |
| M2 Agent and tools | Agent loop, fs/shell/git tools, permissions, checkpoints, diff view, kill switch v1 | Agent edits a repo with approvals; undo restores state | Not started |
| M3 Connectivity | MCP/ACP, Connection Center, L0–L7 for prioritized providers, shim, adapters, rotation, capability file, health probes | Every listed provider has one green level; fallback, diagnostics, manual capture, shim replay demonstrated; MCP tool used | Not started |
| M4 Degradation and sandbox | Turn queue, local-model continuation, offline mode, per-OS sandbox, egress allowlist, audit log, threat review | Network pull mid-turn queues and resolves; escape attempts blocked | Not started |
| M5 Browser | Chromium manager, CDP tools, dock view, responsive matrix, flow recording, installed-browser fallback | Agent builds a page, tests five viewports, logs in through a recorded flow | Not started |
| M6 Android | Runtime manager, AVDs, emulator view, tools, framework flows, software/physical paths | On a host without virtualization, an app builds, installs, and is tapped by the agent | Not started |
| M7 iOS | simctl on macOS, remote-Mac SSH, cloud-device MCP, framework fallback | Same demo as M6 on a Mac and from Windows via remote Mac | Not started |
| M8 Workflows | Skills, marketplace, agent teams, automations | A three-agent team ships a feature; a scheduled automation runs headless | Not started |
| M9 Documents and science | Office, Typst, LaTeX with Typst fallback | Agent produces XLSX, PPTX, PDF, and a compiled paper with citations | Not started |
| M10 Intelligence and voice | Code intelligence, voice input | Symbol/call-graph queries within budget; local dictation works | Not started |
| M11 Release | Hardening, packaging, updater, docs, beta | Signed installers, update/rollback verified, every listed provider green, checklist complete | Not started |

The roadmap consumes the baseline audit `R00`: M0 includes the missing CI/toolchain/traceability
infrastructure, and ADR-0002's staged crate extraction starts at M0/M2.
