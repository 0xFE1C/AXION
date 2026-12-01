# Implementation Plan - Feature 023 - Degradation and Continuity

Status: **Active (M4)** · Last updated: 2026-12-01
Milestone: M4 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADRs: [ADR-0009](../../decisions/ADR-0009-sandbox-per-os.md), [ADR-0025](../../decisions/ADR-0025-turn-queue-degradation.md), [ADR-0026](../../decisions/ADR-0026-remove-l6-l7.md)

## 1. Summary and Approach

When every remote connection level and account fails — or when network connectivity drops mid-turn — AXION **never silently drops a turn** (`NFR-023-01`) and **never degrades silently** (`NFR-023-03`). Instead, `DegradationController` atomically persists the turn in a `redb`-backed `TurnQueue` with idempotent duplicate suppression (`ADR-0025`), offers local-model continuation via real `http://127.0.0.1:11434` Ollama auto-detection gated on a host hardware check (verified deterministically in CI via a loopback Ollama-compatible server + injectable hardware probe), keeps offline local tools (`Filesystem`, `Search`, `Shell`, `Git`, `Document`) 100% operational with zero network calls (`NFR-023-04`), preserves transcript/tool history/checkpoints across mid-session switches with explicit lossy-conversion markers (`REQ-023-02`), and retries queued turns automatically with exponential backoff upon reconnect (`NFR-023-02`).

In parallel, M4 deepens per-OS `ADR-0009` sandbox confinement across Linux (`unshare -rn`, `setpriv --no-new-privs`, confined `HOME`/`TMPDIR`), macOS (best-effort Seatbelt `/usr/bin/sandbox-exec` profile when available, honestly labeled `Partial`), and Windows (confined `USERPROFILE`/`TEMP`, PowerShell/cmd network-exfil pattern blocking, real process-tree kill, honestly labeled `Partial`), verified by an expanded cross-OS S-06 escape-attempt test suite.

## 2. Constitution Check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Local-first continuity: queued turns survive crashes/restarts; offline tools stay usable. |
| II Architecture | PASS | Pure degradation types & banner projections cleanly decoupled; `axion-core` remains `serde` + `thiserror` only. |
| III Security | PASS | Per-OS `ADR-0009` confinement + secret scrubbing + zero plaintext secrets in queue or audit logs. |
| IV Connectivity | PASS | Complements L0–L5 ladder (`005`) with zero L6/L7 (`ADR-0026`); local Ollama fallback is explicit & opt-in. |
| V Quality | PASS | Every AC (`AC-023-01..05`) has a named deterministic test (`TST-023-01..05`) + S-06 sandbox escape tests. |
| VI Supply chain | PASS | Zero new external crate dependencies added; `cargo-deny` and `cargo-audit` stay green. |
| VII UX | PASS | Visible Workbench degradation banner names what failed, what runs instead, queue count, local continue, retry, and switch-back. |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> evidence ledger -> G5 (M4) stop gate. |

## 3. Architecture and Components

- **Durable Turn Queue & Degradation Engine (`crates/axion-services/src/degradation.rs`):**
  - `TurnQueue`: persisted inside `AxionStore` `TABLE_META` (`"degradation:turn_queue_json"`), with `idempotency_key` deduplication, monotonic retry backoff (`base_ms * 2^attempt`, capped), restart persistence, and audit logging. Never drops turns on retry failure (`REQ-023-04` §8).
  - `LocalModelFallback` & `HostHardwareProbe`: probes real Ollama (`http://127.0.0.1:11434/api/tags` or injected loopback URL) and host memory (`>= 4096 MiB` minimum); handles OOM and unconfigured local model gracefully with setup guidance (`REQ-023-01` §8).
  - `ConnectivityMonitor`: bounded probe classifying `Online` / `Degraded` / `Offline` and triggering automatic backoff retry + user resolution notification (`ReconnectResolutionNotice`) upon reconnect (`REQ-023-04`).
  - `MidSessionSwitchReport`: combines `axion_providers::handoff::prepare_handoff` with `AxionStore` events and `WorkspaceCheckpointManager` checkpoints; preserves original opaque/thinking payloads verbatim alongside converted views whenever conversion is lossy (`REQ-023-02` §8).
  - `OfflineToolRouter`: executes `Filesystem`, `Search`, `Shell`, `Git`, and `Document` tools strictly offline with zero network calls (`NFR-023-04`), and queues network-dependent tools (`HttpFetch`, remote MCP) with visible offline state (`REQ-023-03` §8).
  - `DegradationBannerState`: explicit UI projection surfaced in `WorkbenchView.slint` (`NFR-023-03`).
- **Per-OS Sandbox Hardening (`crates/axion-services/src/sandbox.rs`):**
  - Confines `HOME` / `USERPROFILE` / `TMPDIR` / `TEMP` to a sandboxed workspace scratch directory so child shells cannot harvest host `~/.ssh`, `~/.aws`, or `%APPDATA%` credentials.
  - Linux: combines `unshare -rn` (when egress closed) and `setpriv --no-new-privs` (when available) to block privilege escalation in addition to workspace/egress checks.
  - macOS: best-effort `/usr/bin/sandbox-exec` SBPL profile (workspace write confinement + deny-network when egress closed) while honestly reporting `SandboxLevel::Partial` (`ADR-0009`).
  - Windows: blocks PowerShell/cmd outbound downloaders (`Invoke-WebRequest`, `Invoke-RestMethod`, `iwr`, `certutil`, `bitsadmin`) and `%USERPROFILE%`/`%APPDATA%` credential probes while honestly reporting `SandboxLevel::Partial` (`ADR-0009`).
- **Workbench Degradation Banner UI (`ui/WorkbenchView.slint`, `ui/app.slint`):**
  - Renders visible banner showing what failed, what runs instead, queued turn count, `Continue Locally`, `Retry Now`, and `Switch Back to Remote` actions.

## 4. Test Mapping (`test-plan.json`)

| Test ID | AC | Verification File & Test Function |
| --- | --- | --- |
| `TST-023-01` | `AC-023-01` | `crates/axion-services/tests/degradation_continuity.rs::tst_023_01_all_providers_fail_queues_turn_and_offers_local_continuation` |
| `TST-023-02` | `AC-023-02` | `crates/axion-services/tests/degradation_continuity.rs::tst_023_02_mid_session_switch_preserves_history_checkpoints_and_marks_lossy` |
| `TST-023-03` | `AC-023-03` | `crates/axion-services/tests/degradation_continuity.rs::tst_023_03_offline_mode_runs_local_tools_without_network_and_queues_remote` |
| `TST-023-04` | `AC-023-04` | `crates/axion-services/tests/degradation_continuity.rs::tst_023_04_queued_turn_retries_with_backoff_on_reconnect_and_notifies` |
| `TST-023-05` | `AC-023-05` | `crates/axion-app/tests/degradation_continuity_ui.rs::tst_023_05_network_pull_mid_turn_queues_continues_locally_and_completes_on_reconnect` |
| `S-06` | `ADR-0009` | `crates/axion-services/tests/sandbox_escape_hardening.rs` (expanded cross-OS escape suite) |
