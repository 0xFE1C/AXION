# Implementation Plan - Feature 006 - Agent Runtime

Status: **Active (M2)** · Last updated: 2026-12-01
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADRs: [ADR-0002](../../decisions/ADR-0002-crate-layout.md), [ADR-0004](../../decisions/ADR-0004-event-sourced-sessions.md), [ADR-0008](../../decisions/ADR-0008-tool-mcp-acp.md), [ADR-0009](../../decisions/ADR-0009-sandbox-per-os.md)

## 1. Architecture & Module Design

Feature `006-agent-runtime` builds directly on top of Feature `003` (`axion-storage`), Feature `004` (`axion-providers` + `DeterministicMockProvider`), and Feature `008` (`PermissionPolicy`, `SandboxedExecutor`, `KillSwitchCoordinator`).

| Module | Crate | Responsibility |
| --- | --- | --- |
| `checkpoints.rs` | `axion-services` | Transactional workspace file checkpoints + persistent `redb::Savepoint` linkage; atomic `undo_checkpoint` restoring pre-edit file bytes and removing newly created files; `REQ-006-03` §8 missing-checkpoint fallback via `git checkout --` / `git status` report + issue link. |
| `tools.rs` | `axion-services` | Native tool registry (`fs_read`, `fs_write`, `fs_edit`, `shell_exec`, `git_status`, `git_diff`) declaring name, JSON Schema, `ActionCategory`, timeout, and output cap (ADR-0008); every call passes `PermissionPolicy` + `SandboxedExecutor`, produces exact unified diffs for `ApprovalPrompt`, captures pre-mutation checkpoints, and treats outputs as untrusted data (Art. III.2). |
| `context.rs` | `axion-services` | Extends `ContextVirtualizer` with pinned context items and resolved `@` mentions (`file`, `folder`, `url`, `session`), preserving all pinned items & mentions across compaction while dropping L1 tokens strictly below budget (`AC-006-02`, `AC-006-06`, `NFR-006-03`), plus `REQ-006-02` §8 compaction-failure manual-trim error path. |
| `agent.rs` | `axion-services` | Streaming, cancelable (`<= 1 s`) `AgentRuntime` loop over `DeterministicMockProvider` / `AiGateway`, visible `AgentPlan` / task list, enforced `AgentBudget` (`max_steps`, `max_tokens`, `max_cost_usd`, `max_duration_ms`, plus `REQ-006-04` §8 conservative fallback when accounting unavailable), HITL approval pause/resume, `resume_session`, `fork_session`, and deterministic `SessionRecorder` / `replay_session` (`AC-006-05`, `NFR-006-04`) with `REQ-006-05` §8 non-determinism quarantine. |
| `WorkbenchView.slint` & `main.rs` | `axion-ui` / `axion-app` | Renders visible agent plan/task list in the `Tasks` dock tab, inline diff & HITL approval banner (`Approve Once` / `Always Allow` / `Reject`), Savepoint `Rollback` / Undo button, and non-blocking off-thread execution (`NFR-006-02`). |

## 2. Requirements & Fallback Design

- **`REQ-006-01` (Streaming tool loop + `<= 1 s` cancel):**
  - Streams provider deltas asynchronously; registers active agent turn & spawned tool processes with `KillSwitchCoordinator`.
  - Cancellation interrupts streaming immediately, escalates to OS process-tree termination if a tool ignores cancellation (`REQ-006-01` §8), preserves all partial streamed text/events in `redb`, and keeps the session usable (`NFR-006-01`).
- **`REQ-006-02` (Context tokens, compaction, pinned items & `@` mentions):**
  - Resolves `@` mentions (`file`, `folder`, `url`, `session`) into pinned context records persisted per session.
  - Compaction summarizes older L2 events into a `StateCheckpoint` (bounded memory, `NFR-006-03`) while re-injecting every pinned item & resolved `@` mention verbatim so L1 token count drops below budget (`AC-006-02`, `AC-006-06`).
  - **§8 Fallback:** If the summarizer returns an error, compaction stops the turn cleanly with `AXION_ERR_COMPACTION_FAILED` and exposes a `manual_trim_candidates` list for operator manual trimming.
- **`REQ-006-03` (Resume, fork, workspace checkpoints & undo):**
  - `resume_session` reloads persisted events, plan, and latest checkpoint.
  - `fork_session` clones events up to a chosen sequence plus checkpoint metadata into a brand-new session ID without mutating the parent session.
  - Before any mutating `fs_write` / `fs_edit` / `shell_exec`, `WorkspaceCheckpointManager` snapshots affected files into content-addressed `redb` artifacts and records a `WorkspaceCheckpointRecord`; `undo_checkpoint` restores exact pre-edit bytes and deletes newly created files.
  - **§8 Fallback:** If a checkpoint record is missing, falls back to `git status --porcelain` / `git checkout --`, reports untracked or unrestorable files, and references an issue link.
- **`REQ-006-04` (Visible plan & step/token/cost/time budgets):**
  - Maintains a structured `AgentPlan` (`Vec<PlanTask>`) projected into the `Tasks` dock tab and persisted per session.
  - Checks step, token, cost USD, and wall-clock duration budgets before every loop iteration; exceeding any limit halts the turn cleanly with `BudgetLimitHit` report (`AC-006-04`).
  - **§8 Fallback:** When cost/token accounting is unavailable (`budget_accounting_available == false`), applies a conservative step limit (`CONSERVATIVE_FALLBACK_MAX_STEPS = 4`) and emits a visible warning.
- **`REQ-006-05` (Deterministic session replay):**
  - `record_session_transcript` serializes canonical session events into a `RecordedSessionFixture`; `replay_session` re-executes scripted provider turns against `DeterministicMockProvider` and compares canonical event traces byte-for-byte (`NFR-006-04`).
  - **§8 Fallback:** If divergence appears, writes a quarantined divergence report artifact, surfaces exact event index delta, and refuses silent pass.

## 3. Test Mapping (`test-plan.json`)

| Test ID | AC | Verification File & Test Function |
| --- | --- | --- |
| `TST-006-01` | `AC-006-01` | `crates/axion-services/tests/agent_runtime_acceptance.rs::tst_006_01_streaming_turn_cancels_within_1s_and_preserves_partial_transcript` |
| `TST-006-02` | `AC-006-02` | `crates/axion-services/tests/agent_runtime_acceptance.rs::tst_006_02_compaction_updates_tokens_and_preserves_pinned_and_mentions` |
| `TST-006-03` | `AC-006-03` | `crates/axion-services/tests/agent_runtime_acceptance.rs::tst_006_03_resume_fork_checkpoint_and_atomic_undo` |
| `TST-006-04` | `AC-006-04` | `crates/axion-services/tests/agent_runtime_acceptance.rs::tst_006_04_visible_plan_and_step_token_cost_time_budgets` |
| `TST-006-05` | `AC-006-05` | `crates/axion-services/tests/agent_runtime_acceptance.rs::tst_006_05_recorded_session_replays_deterministically_with_mock` |
| `TST-006-06` | `AC-006-06` | `crates/axion-services/tests/agent_runtime_acceptance.rs::tst_006_06_long_session_compaction_bounded_memory_drops_below_budget` |
| `M2-EXIT` | M2 Exit | `crates/axion-app/tests/agent_runtime_e2e_ui.rs::tst_m2_exit_agent_edits_repo_with_approval_and_undo_restores_state` |
