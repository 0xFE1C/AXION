# Feature → Code Map

Status: Baseline map (R00, 2026-12-01). "Partial" means code exists but has no passing acceptance
evidence; "None" means greenfield. This map prevents a new agent from rebuilding what exists or
trusting code that R00 flags as defective.

| Feature | Current code | Status | Notes |
| --- | --- | --- | --- |
| 001 app-shell | `ui/`, `crates/axion-app/src/appearance.rs`, `theme.slint` | Partial | 9 themes exist; snapshot harness missing |
| 002 onboarding | `ui/OnboardingView.slint`, `crates/axion-core/src/onboarding.rs` | Partial | No end-to-end Ollama test |
| 003 storage | `crates/axion-storage/` | Partial | No backup-before-migration; restore swallows errors |
| 004 provider gateway | `crates/axion-providers/` | Partial | Adapters exist; no fixture replay/fuzz |
| 005 account connections | — (no `axion-auth`) | None | Playbooks + provider map only |
| 006 agent runtime | `crates/axion-core/src/{context,dag}.rs` | Partial | No deterministic replay evidence |
| 007 tools/MCP/ACP | `crates/axion-core/src/mcp.rs` | Partial | Protocol outdated; replace with `rmcp` |
| 008 permissions/sandbox | `crates/axion-core/src/permissions.rs`, `runtime-desktop/src/safety.rs` | Partial | Kill switch is a flag; no OS sandbox |
| 009 session UI | `ui/WorkbenchView.slint` | Partial | Transcript not virtualized |
| 010 embedded browser | `crates/axion-runtime-browser/` | Partial | Compositor defaults to Wry; CDP tools incomplete |
| 011 Android | `crates/axion-runtime-mobile/src/android.rs` | Partial | Windows hypervisor always WHPX; no provisioning |
| 012 iOS | `crates/axion-runtime-mobile/src/ios.rs` | Partial | No Xcode detection; fabricated cloud adapter |
| 013 skills | `crates/axion-core/src/extensions.rs` | Partial | No marketplace/trust gating |
| 014 agent teams | `crates/axion-core/src/teams.rs`, `worktree.rs` | Partial | No three-agent demo |
| 015 automations | `crates/axion-core/src/automations.rs` | Partial | No missed-run policy |
| 016 office | `crates/axion-runtime-office/` | Partial | XLSX only; no PPTX writer |
| 017 science | — | None | Typst/LaTeX greenfield |
| 018 code intelligence | `crates/axion-codegraph/` | Partial | Bare-name call edges; stale edges |
| 019 voice | — | None | Greenfield |
| 020 packaging | — | None | Greenfield |
| 021 connectivity shim | `crates/axion-core/src/ipc.rs` only | Removed | Tombstone, ADR-0026 |
| 022 custom adapters | — | None | Greenfield |
| 023 degradation | — | None | Greenfield |
| 024 provider playbooks | `.specs/plan/providers/` | Docs only | No live verification; S-09 pending |

## Rule

Read the feature `spec.md` before touching a mapped path. A partial path is not a green path; R00
§8 lists the defects that must be fixed under the owning feature.