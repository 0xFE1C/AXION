# Implementation Plan - Feature 008 - Permissions, Sandbox, and Kill Switch

Status: **Active (M2)** · Last updated: 2026-12-01
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADRs: [ADR-0002](../../decisions/ADR-0002-crate-layout.md), [ADR-0009](../../decisions/ADR-0009-sandbox-per-os.md)

## 1. Architecture & Crate Ownership

Per [ADR-0002](../../decisions/ADR-0002-crate-layout.md), pure policy evaluation, scope matching, approval prompt rendering, and secret redaction live in `axion-core` (zero I/O, zero UI, zero `unsafe`). OS process-tree termination, platform sandbox probing, escape enforcement, and append-only `redb` audit persistence live in `axion-runtime-desktop` and `axion-services`. Slint approval banner and kill-switch status UI live in `ui/WorkbenchView.slint` and `axion-app`.

| Module | Crate | Responsibility |
| --- | --- | --- |
| `permissions.rs` | `axion-core` | Scoped allow/ask/deny rules (`PathGlob`, `Domain`, `CommandPattern`, `Any`), revocable `AlwaysAllow` grants, exact `ApprovalPrompt` builder (command, diff, URL, §8 raw fallback), `redact_secrets`, and sandbox capability/policy domain models. |
| `safety.rs` | `axion-runtime-desktop` | Upgrades `HardwareKillSwitch` (resolving GitHub Issue `#6`) to track real OS child process trees and terminate them (`TERM` -> `KILL` / `taskkill /T /F`) within `<= 1 s`, writing secret-redacted audit records. |
| `sandbox.rs` | `axion-services` | Per-OS capability probe (`probe_platform_sandbox` honoring `NFR-008-04` and ADR-0009), canonical path confinement, network egress allowlist enforcement, optional Linux network namespace (`unshare -rn`) isolation, escape-attempt blocking & audit logging (`AC-008-05`), and §8 unavailable-sandbox warning + Full Access guard. |
| `killswitch.rs` | `axion-services` | `KillSwitchCoordinator` tracking running agents (cancellation tokens), tools, emulators, browser sessions, and OS child process trees; deterministic `<= 1 s` tree kill with forced-termination escalation (`REQ-008-04` §8), structured `KillSwitchReport`, and append-only `redb` audit record (`NFR-008-02`, `NFR-008-03`). |
| `WorkbenchView.slint` & `app.slint` | `axion-ui` / `axion-app` | Renders exact approval payload (command, diff, URL, or raw fallback), revocable scoped "Always Allow" option, honest platform sandbox guarantee badge (`NFR-008-04`), and Kill Switch report banner. |

## 2. Requirements & Fallback Design

- **`REQ-008-01` (Scoped allow/ask/deny rules):**
  - Precedence: explicit `Deny` rule > matching revocable `AlwaysAllow` / `Allow` rule > matching `Ask` rule > base `PermissionTier` matrix (`evaluate_permission`).
  - **§8 Fallback:** Malformed scope patterns or un-evaluable requests fail closed (`Deny` + explicit ask prompt with error reason) and log the refusal.
- **`REQ-008-02` (Exact approval dialog & revocable `AlwaysAllow`):**
  - `ApprovalPrompt` carries `exact_command`, `unified_diff`, `target_url`, and `always_allow_scope`.
  - Granting "Always Allow" installs a scoped rule with a unique `rule_id` that can be revoked immediately (`revoke_rule`), restoring `Ask`/`Deny` on the next call.
  - **§8 Fallback:** When a diff cannot be rendered (e.g., binary or oversized file), `ApprovalPrompt` falls back to raw command + file path and sets `requires_explicit_confirmation = true`.
- **`REQ-008-03` (OS sandbox & network egress allowlist):**
  - `probe_platform_sandbox()` reports exact OS capability (`Enforced` / `Partial` / `Unavailable`) and UI guarantee text (`NFR-008-04`):
    - Linux: inspects `/proc/sys/kernel/osrelease` and `/sys/kernel/security/lsm` (`landlock`) plus `unshare -rn` network namespace support.
    - macOS: inspects `/usr/bin/sandbox-exec` and reports honest best-effort Seatbelt (`Partial`) per ADR-0009.
    - Windows: reports honest M2 workspace/egress policy + process-tree confinement (`Partial`; full AppContainer + Job Object hardening lands at M4 per spec §1).
  - Canonicalizes workspace paths (blocking `..`, symlink escapes, and sensitive host paths) and validates URLs/shell egress against `EgressAllowlist`. Every blocked attempt appends a secret-redacted `sandbox_escape_blocked` audit row (`AC-008-05`).
  - **§8 Fallback:** When sandbox capability is `Unavailable`, refuses unattended execution unless `PermissionTier::FullAccessAutonomous`, emitting a plain-language warning and issue link.
- **`REQ-008-04` (Kill switch `<= 1 s` & report):**
  - Cancels in-process agents, emulators, and browser handles immediately via shared cancellation signals, discovers full OS process trees (Linux `/proc` PPID walk + process group; macOS `ps` PPID walk; Windows `taskkill /PID <pid> /T /F`), sends graceful termination first, and escalates to forced kill within `<= 150 ms` if any process ignores `SIGTERM` (`REQ-008-04` §8).
  - Returns `KillSwitchReport` listing every stopped agent, tool, emulator, browser session, terminated PID, forced escalations, and measured latency (`<= 1000 ms`, `NFR-008-01`).

## 3. Security & Privacy Controls

- Zero `unsafe` code across all workspace crates (`unsafe_code = "deny"`).
- `redact_secrets` strips API tokens (`sk-`, `sk-ant-`, `AIza`, `ghp_`, `Bearer `, `api_key=`, `token=`, `password=`) before any audit record is persisted (`NFR-008-03`).
- `TABLE_AUDIT_LOG` in `redb` is strictly append-only (`NFR-008-02`); monotonic sequences verify no mutation or deletion.

## 4. Test Mapping (`test-plan.json`)

| Test ID | AC | Verification File & Test Function |
| --- | --- | --- |
| `TST-008-01` | `AC-008-01` | `crates/axion-services/tests/permissions_sandbox_killswitch.rs::tst_008_01_scoped_rules_evaluate_and_log_decisions` |
| `TST-008-02` | `AC-008-02` | `crates/axion-app/tests/permissions_sandbox_killswitch_ui.rs::tst_008_02_approval_dialog_exact_payload_and_revocable_always_allow` |
| `TST-008-03` | `AC-008-03` | `crates/axion-services/tests/permissions_sandbox_killswitch.rs::tst_008_03_platform_sandbox_egress_allowlist_and_ui_guarantee` |
| `TST-008-04` | `AC-008-04` | `crates/axion-services/tests/permissions_sandbox_killswitch.rs::tst_008_04_kill_switch_stops_all_subsystems_and_reports` |
| `TST-008-05` | `AC-008-05` | `crates/axion-services/tests/permissions_sandbox_killswitch.rs::tst_008_05_escape_attempt_suite_blocked_and_audited_without_secrets` |
| `TST-008-06` | `AC-008-06` | `crates/axion-services/tests/permissions_sandbox_killswitch.rs::tst_008_06_kill_switch_terminates_stubborn_process_tree_under_1s` |
