# Gate G5 (M2 Agent and Tools) Report — 2026-12-01

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M2 — Agent and tools (`008-permissions-sandbox-killswitch`, `006-agent-runtime`) + approved CI Node 24 cleanup**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46639683737`](https://github.com/0xFE1C/AXION/actions/runs/46639683737) (`f689a90611f59c655ef57caa00c5a437f0902304`, **9/9 jobs green across Linux, Windows, and macOS, 0 deprecation warnings**)

> **Gate rule:** No M3 (`005-account-connections`, `007-tool-registry-mcp-acp`, `022-custom-adapters`, `024-provider-playbooks`; `021` permanently removed per ADR-0026) production feature work starts until the product owner provides written approval of this G5 M2 report.

---

## 1. What Was Completed

All **10 M2 tasks** (`TASK-008-01`..`05`, `TASK-006-01`..`05`) covering **9 requirements** and **12 acceptance criteria** (`AC-008-01`..`06`, `AC-006-01`..`06`) plus the approved CI Node 24 migration are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl):

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **CI Node 24 Cleanup** | Upgraded `actions/checkout@v4` -> `@v7` and `actions/upload-artifact@v4` -> `@v7` in `.github/workflows/ci.yml`, eliminating all Node 20 runner deprecation warnings | `d4142d6` | [`m2-final-ci.json`](evidence/m2/m2-final-ci.json) | DONE |
| **008-permissions-sandbox-killswitch** (`TASK-008-01`..`05`) | Authored [`008-permissions-sandbox-killswitch/plan.md`](../features/008-permissions-sandbox-killswitch/plan.md); implemented pure scoped allow/ask/deny policy (`PathGlob`, `Domain`, `CommandPattern`, fail-closed malformed glob, revocable `AlwaysAllow`, exact `ApprovalPrompt` + §8 raw fallback, `redact_secrets`) in `axion-core::permissions`; upgraded `HardwareKillSwitch` (`axion-runtime-desktop::safety`) & added `KillSwitchCoordinator` (`axion-services::killswitch`) for real `<= 1 s` OS process-tree termination (graceful `TERM` -> forced `SIGKILL` / `taskkill /T /F`), closing GitHub Issue [#6](https://github.com/0xFE1C/AXION/issues/6); built per-OS `probe_platform_sandbox` + `SandboxedExecutor` (canonical workspace confinement, egress allowlist, Linux `unshare -rn`, §8 unavailable-sandbox Full Access guard, secret-redacted audit log); wired approval/sandbox/kill-switch UI in `WorkbenchView.slint`, `app.slint`, and `main.rs` | `d4142d6`, `8d4f4ae` | [`f008-permissions-sandbox-killswitch.log`](evidence/m2/f008-permissions-sandbox-killswitch.log) | DONE |
| **006-agent-runtime** (`TASK-006-01`..`05`) | Authored [`006-agent-runtime/plan.md`](../features/006-agent-runtime/plan.md); built content-addressed `WorkspaceCheckpointManager` + atomic `undo_checkpoint` + §8 git fallback (`checkpoints.rs`), ADR-0008 `NativeToolRegistry` (`fs_read`, `fs_write`, `fs_edit`, `shell_exec`, `git_status`, `git_diff` with untrusted-data tagging and output caps in `tools.rs`), pinned context & `@` mention (`file`/`folder`/`url`/`session`) preservation + bounded-batch compaction (`MAX_COMPACT_BATCH_EVENTS = 256`) + §8 manual-trim failure report (`context.rs`), and streaming cancelable (`<= 1 s`) `AgentRuntime` with visible `AgentPlan`, enforced step/token/cost/time + §8 conservative budgets, HITL pause/resume, `resume_session`, `fork_session`, deterministic replay + §8 divergence quarantine (`agent.rs`), plus Windows Git `core.autocrlf=false` test fix (`f689a90`) | `e532abc`, `8a35f5f`, `f689a90` | [`f006-agent-runtime.log`](evidence/m2/f006-agent-runtime.log), [`m2-agent-repo-edit-workbench.png`](evidence/m2/m2-agent-repo-edit-workbench.png) | DONE |
| **M2 Exit Verification & G5 Report** | Fresh debug build (`target/debug/axion-app`, `616M`), full local workspace suite (**79/79 passed**), 3-OS CI confirmation (**9/9 green**), and this G5 Gate Report | *(this commit)* | [`m2-local-demo.log`](evidence/m2/m2-local-demo.log), [`m2-final-ci.json`](evidence/m2/m2-final-ci.json) | DONE |

---

## 2. M2 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green, 0 deprecation warnings)**

Verified on GitHub Actions run [`46639683737`](https://github.com/0xFE1C/AXION/actions/runs/46639683737) (`f689a90611f59c655ef57caa00c5a437f0902304`, full JSON record in [`m2-final-ci.json`](evidence/m2/m2-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** | [Job `142615261679`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261679) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** | [Job `142615261843`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261843) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** | [Job `142615261689`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261689) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** | [Job `142615261844`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261844) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** | [Job `142615261391`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261391) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** | [Job `142615261672`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261672) |
| Test (`linux`) | `ubuntu-latest` | **PASS** | [Job `142615261740`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261740) |
| Test (`windows`) | `windows-latest` | **PASS** | [Job `142615261795`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261795) |
| Test (`macos`) | `macos-latest` | **PASS** | [Job `142615261694`](https://github.com/0xFE1C/AXION/actions/runs/46639683737/job/142615261694) |

**Local M2 final fresh verification on `f689a90`** ([`m2-local-demo.log`](evidence/m2/m2-local-demo.log), host: Arch Linux x86_64, AMD Ryzen 5 5600H 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`616M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `slint`, `image`.
- `cargo test --workspace --no-fail-fast`: **79 passed, 0 failed, 0 ignored** (up from 64 in M1 and 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 allowed transitive `unmaintained` warnings).

### 2.2 Agent Edits Repo With Approvals & Undo Restores State (M2 Exit Criterion) — **PASS**

Verified end-to-end across Linux, Windows, and macOS by `tst_m2_exit_agent_edits_repo_with_approval_and_undo_restores_state` in `crates/axion-app/tests/agent_runtime_e2e_ui.rs`:
1. Initializes a real Git repository containing `src/lib.rs` and installs a scoped `Ask` rule (`src/**`) on `fs_edit`.
2. Runs `AgentRuntime::run_turn_with_mock` off-thread on a background `tokio` runtime (`NFR-006-02`); execution pauses in `AwaitingApproval` before modifying disk, emitting an exact unified diff in `ApprovalPrompt`.
3. Renders the approval dialog, honest platform sandbox guarantee strip, and visible `AgentPlan` in `Tasks` dock headlessly via Slint `AppWindow`.
4. After operator approval (`resume_after_approval`), the agent captures a content-addressed pre-mutation checkpoint in `redb`, writes the approved edit to `src/lib.rs`, updates transcript with Approval + Diff + Savepoint Rollback cards, and marks `Tasks` completed. Visually verified in [`m2-agent-repo-edit-workbench.png`](evidence/m2/m2-agent-repo-edit-workbench.png).
5. Invoking `WorkspaceCheckpointManager::undo_checkpoint` restores `src/lib.rs` byte-for-byte to original Git `HEAD` content and leaves `git status --porcelain` completely clean.

### 2.3 Feature `008-permissions-sandbox-killswitch` (`AC-008-01`..`06`) — **PASS (6/6 ACs)**

All 6 planned tests (`TST-008-01`..`06`) are `passing` in [`test-plan.json`](test-plan.json) and verified across Linux, Windows, and macOS ([`f008-permissions-sandbox-killswitch.log`](evidence/m2/f008-permissions-sandbox-killswitch.log)):
- **`AC-008-01` (`TST-008-01`):** Scoped path glob (`**/.env*`), wildcard domain (`*.rust-lang.org`), command pattern (`git push*`), and malformed-glob fail-closed (`REQ-008-01` §8) decisions all evaluate deterministically and append monotonically to `TABLE_AUDIT_LOG`.
- **`AC-008-02` (`TST-008-02`):** Slint approval banner displays exact command, unified diff, URL, and raw command+path fallback when a diff cannot render (`REQ-008-02` §8); scoped `AlwaysAllow` grants can be revoked immediately, restoring `Ask`.
- **`AC-008-03` & `NFR-008-04` (`TST-008-03`):** `probe_platform_sandbox()` reports honest per-OS capability (`Linux Sandbox: Enforced (kernel 7.3.6-arch1-1, Landlock FS+TCP + netns + workspace/egress policy)` on Arch host; `Partial` on macOS/Windows with explicit ADR-0009 M4 note); unavailable sandbox refuses non-`FullAccess` runs and warns with issue link under `FullAccess` (`REQ-008-03` §8).
- **`AC-008-04` (`TST-008-04`):** Kill Switch stops running agent, live OS child tool process, emulator handle, and browser handle in **15 ms** (`<= 1000 ms`) and records structured `KillSwitchReport`.
- **`AC-008-05` & `NFR-008-02`..`03` (`TST-008-05`):** Escape attempts (`..` traversal, real symlink escape, `/etc/passwd`, shell `curl` to disallowed host embedding fake API key & Bearer token, raw `nc`) are all blocked, logged append-only, and contain **0 plaintext secrets** (`[REDACTED]` verified).
- **`AC-008-06` & `NFR-008-01` (`TST-008-06`, closed Issue [#6](https://github.com/0xFE1C/AXION/issues/6)):** Real 4-PID `SIGTERM`-ignoring parent + grandchild process tree terminated via forced `SIGKILL` escalation in **155 ms** (`<= 1000 ms`, `remaining_alive_pids = []`).

### 2.4 Feature `006-agent-runtime` (`AC-006-01`..`06`) — **PASS (6/6 ACs)**

All 6 planned tests (`TST-006-01`..`06`) are `passing` in [`test-plan.json`](test-plan.json) and verified across Linux, Windows, and macOS ([`f006-agent-runtime.log`](evidence/m2/f006-agent-runtime.log)):
- **`AC-006-01` & `NFR-006-01` (`TST-006-01`):** Mid-stream cancellation stopped in **1 ms** (`<= 1000 ms`), persisted partial text (`chunk_0 chunk_1 [cancelled]`), and kept the session usable for follow-up turns.
- **`AC-006-02` (`TST-006-02`):** Resolved `@file`, `@folder`, `@url`, and `@session` mentions plus manual pin survived compaction verbatim while L1 dropped from `2668 -> 338` tokens (`<= 600` budget); failing summarizer triggers `REQ-006-02` §8 manual-trim error cleanly.
- **`AC-006-03` (`TST-006-03`):** Independent session fork & resume, pre-mutation checkpoints on `fs_edit` and `fs_write`, exact atomic Undo, and missing-checkpoint `git checkout -- .` fallback (`REQ-006-03` §8) verified on all 3 OSes.
- **`AC-006-04` (`TST-006-04`):** Visible `AgentPlan` persisted and projected; step, token, cost USD, time, and conservative fallback (`CONSERVATIVE_FALLBACK_MAX_STEPS = 4`, `REQ-006-04` §8) budgets all halt turns cleanly with explicit reports.
- **`AC-006-05` & `NFR-006-04` (`TST-006-05`):** Recorded multi-step tool session replayed deterministically byte-for-byte with `DeterministicMockProvider`; injected divergence triggers `REQ-006-05` §8 quarantine artifact & divergence index report.
- **`AC-006-06` & `NFR-006-03` (`TST-006-06`):** 600-event long session (`15,044` tokens) compacted across 3 bounded batches (`max_batch_events_loaded = 256 <= 256`) down to **`269` tokens** (`<= 1200` budget) while preserving manual pin & `@README.md`.

---

## 3. Decisions Made & Assumptions Updated

- **[`ADR-0008-tool-mcp-acp.md`](../decisions/ADR-0008-tool-mcp-acp.md):** M2 native tools (`fs_read`, `fs_write`, `fs_edit`, `shell_exec`, `git_status`, `git_diff`) declare JSON schemas, permission classes, timeouts, and output caps with untrusted-data tagging; `rmcp` 3.12 & ACP v1 integration lands in M3 (`007-tool-registry-mcp-acp`).
- **[`ADR-0009-sandbox-per-os.md`](../decisions/ADR-0009-sandbox-per-os.md):** Implemented honest per-OS capability probe (`probe_platform_sandbox`), workspace/egress confinement, Linux `unshare -rn` network namespace isolation, and 100% safe-Rust (`unsafe_code = "deny"`) process-tree kill switch across Linux, macOS, and Windows. Full kernel Landlock/seccomp helper, signed macOS App Sandbox helper, and Windows AppContainer/Job Object hardening remain scheduled for M4 per `008/spec.md` §1.
- **[`ADR-0026-remove-l6-l7.md`](../decisions/ADR-0026-remove-l6-l7.md):** Strictly upheld — zero L6/L7, cookie, `localStorage`, or web-transport code exists; feature `021` remains a removed tombstone.
- **R00 §8 Issue Disposition:** Closed Issue [#6](https://github.com/0xFE1C/AXION/issues/6) (3 of 8 baseline defects now closed: `#6`, `#7`, `#8`). Five remain open by milestone schedule: [#1](https://github.com/0xFE1C/AXION/issues/1) (MCP — M3), [#2](https://github.com/0xFE1C/AXION/issues/2) (Codegraph — M10), [#3](https://github.com/0xFE1C/AXION/issues/3) (Browser — M5), [#4](https://github.com/0xFE1C/AXION/issues/4) (Android — M6), [#5](https://github.com/0xFE1C/AXION/issues/5) (iOS — M7).

---

## 4. Risks and Unknowns

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Full kernel per-OS sandbox hardening scheduled for M4** | M2 enforces canonical path confinement, egress allowlist, secret env scrubbing, Linux `unshare -rn`, and real process-tree kills, while full Landlock helper / signed macOS App Sandbox / Windows AppContainer land in M4 (`008/spec.md` §1). | UI states the exact measured host guarantee (`NFR-008-04`); M4 (`023` + ADR-0009 hardening) completes full OS kernel sandboxing. | Security |
| **Live provider verification deferred until S-09 (M3)** | M1/M2 agent and provider loops are verified with `DeterministicMockProvider` and loopback wire servers; no live vendor credentials or endpoints have been contacted. | Execute S-09 in M3 only with explicit owner consent/credentials, or keep M3 fixture/mock-verified where live accounts are not supplied. | Engineering |
| **7 transitive `unmaintained` RustSec warnings** | Zero known CVEs or unsoundness (`bincode`, `chrono`, `pin-utils`, `ttf-parser`, `zbus` sub-crates via Slint/keyring). | Keep `cargo-audit` active in CI; track upstream Slint/keyring releases. | Engineering |

---

## 5. Blocked Capabilities

No M2 exit criterion is blocked. Two non-blocking host/schedule deltas are reported per `AGENTS.md`:

```
Blocked: Local `cargo-deny` and `rustup` execution on the Arch Linux developer host
Tried: Local PATH inspection (`which cargo-deny rustup`); Arch Linux system `rust 1:1.100.0-1` omits `rustup` and `cargo-deny`.
Result: `cargo deny check` runs in CI rather than locally on this host.
Ships instead: `cargo-deny` runs on every push/PR in GitHub Actions CI (verified green on Job 142615261391 in Run 46639683737).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

```
Blocked: Full signed macOS App Sandbox helper & Windows AppContainer confinement in M2
Tried: Evaluated per-OS requirements under ADR-0009, workspace `unsafe_code = "deny"`, and `008/spec.md` §1 milestone phasing.
Result: Signed macOS App Sandbox helper and Windows AppContainer require OS signing/packaging and dedicated M4 hardening.
Ships instead: Honest per-OS capability probe (`Partial` on macOS/Windows, `Enforced` on Linux kernel >= 6.7 with Landlock + netns), canonical workspace path confinement, network egress allowlist, secret scrubbing, and real <= 1s OS process-tree termination on all 3 OSes.
User loses: Full kernel-level macOS App Sandbox / Windows AppContainer isolation until M4.
Issue: Tracked per approved milestone schedule for M4 (Degradation and sandbox).
```

---

## 6. Open Questions for the Product Owner

1. **Gate G5 (M2) Sign-off & M3 Authorization:** Do you approve exiting **M2 — Agent and tools** and starting **M3 — Connectivity** (`005-account-connections`, `007-tool-registry-mcp-acp`, `022-custom-adapters`, `024-provider-playbooks`; `021` permanently removed per ADR-0026; closing GitHub Issue `#1` for MCP)?
   - **Recommended default:** Approve G5 (M2) and authorize M3.
2. **S-09 Live Provider Smoke Tests in M3:** Per prior instructions, no live provider login or real API credentials are used without explicit authorization. For M3 (`005` / `024`), should we implement the full Connection Center, L0–L5 ladder, custom adapters, MCP (`rmcp` + `ClientLifecycleMode::Auto`), diagnostics, manual capture, and provider playbooks verified strictly via **local loopback mock servers, local fixtures, and deterministic contract tests** (keeping live vendor S-09 checks explicitly pending owner-supplied test credentials)?
   - **Recommended default:** Yes — verify all M3 connectivity, MCP, rotation, fallback, diagnostics, and manual-capture paths deterministically offline/loopback with zero real credentials, and keep live vendor green claims explicitly gated on owner-provided S-09 credentials.

---

## 7. Proposed Next Phase

- **Next milestone:** **M3 — Connectivity** (per [`.specs/plan/milestones.md`](../plan/milestones.md)):
  - **Feature `005-account-connections` (`TASK-005-01`..`05`):** OS keychain + encrypted fallback (`ADR-0020`), supported L0–L5 account connection ladder (`ADR-0007`, strictly zero L6/L7 per `ADR-0026`), Connection Center UI, multi-account rotation (`ADR-0022`), and diagnostics.
  - **Feature `007-tool-registry-mcp-acp` (`TASK-007-01`..`05`):** Unified tool registry, MCP client upgrade (`rmcp` / stateless 2026-07-28 + 2025-11-25 compat, untrusted annotations per `ADR-0008`, closing GitHub Issue [#1](https://github.com/0xFE1C/AXION/issues/1)), and ACP v1 / subprocess fallback.
  - **Feature `022-custom-adapters` (`TASK-022-01`..`05`):** Declarative custom provider adapter format (`ADR-0024`), capability file (`ADR-0021`), and connection probes.
  - **Feature `024-provider-playbooks` (`TASK-024-01`..`06`):** Provider connection playbooks across L0–L5, fallback/diagnostics/manual-capture flows, and contract verification (`021` permanently tombstone).
