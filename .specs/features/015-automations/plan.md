# Plan - Feature 015 - Automations

Status: **Authoritative (M8 — approved at G5 M7, 2026-12-02)** · Milestone: M8
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md)

## 1. Summary and approach

`axion-services::automation_engine` extends `AutomationScheduler` (`automations.rs`) into a durable, crash-safe headless workflow runner supporting all five trigger types (`Schedule`, `FileChange`, `GitEvent`, `LocalWebhook`, `Manual`), strict stored permission-profile caps (`NFR-015-01`), exponential retry backoff (`NFR-015-02`), failure isolation between automations (`NFR-015-04`), durable `redb` run history & unread in-app notification fallback (`NFR-015-03`), and deterministic missed-run catch-up on app launch (`AC-015-03`).

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Headless scheduled and event-driven workflows with durable history, notifications, retries, and missed-run policies. |
| II Architecture | PASS | Trigger adapters (`cron`, file hash watcher, git HEAD watcher, loopback HTTP webhook listener, manual) feed one permission-capped headless runner. |
| III Security | PASS | Stored `HeadlessPermissionProfile` strictly caps headless execution (cannot exceed user-approved profile; revoked profile immediately blocks); webhook deduplication prevents replay storms; secrets redacted. |
| IV Connectivity | PASS | Strictly local triggers (`127.0.0.1` loopback webhook, no cloud scheduling). |
| V Quality | PASS | `TST-015-01`..`03` verify all 5 triggers + headless permission cap, durable history + retry backoff + failure isolation + notification fallback, and app-closed missed-run catch-up across DB reopen. |
| VI Supply chain | PASS | Zero new third-party crates. |
| VII UX | PASS | Completed, failed, retried, and missed-run catch-up executions surface cleanly in Mission Control `Delivery history` with unread indicators. |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> evidence ledger (`TASK-015-01`..`05`). |

## 3. Architecture and components

- `crates/axion-services/src/automation_engine.rs`:
  - `AutomationTriggerSpec` (`Schedule`, `FileChange`, `GitEvent`, `LocalWebhook`, `Manual`).
  - `HeadlessPermissionProfile` (`max_tier`, `allowed_categories`, `revoked`), `RetryPolicy` (`max_retries`, `base_backoff_ms`), `MissedRunPolicy` (`RunOnceOnLaunch` default, `SkipMissed`, `CatchUpBounded { max_runs }`).
  - `AutomationSpec`, `AutomationRunDetail`, `AutomationNotification`, `QueuedTriggerIntent`.
  - `HeadlessAutomationEngine`: persists specs, run history, retry schedules, and unread notifications durably in `AxionStore` + atomic JSON state mirror; runs loopback HTTP POST webhook receiver (`LocalWebhookServer`); enforces permission cap & revocation; isolates failing automations from healthy siblings (`NFR-015-04`); reconciles missed scheduled runs upon launch (`AC-015-03`, including backward clock/DST safety).

## 4. Data model and storage

- Automation definitions and run summaries persist in `TABLE_AUTOMATIONS`, `TABLE_AUTOMATION_RUNS`, and `TABLE_AUDIT_LOG` in `AxionStore`, accompanied by detailed durable metadata (retries, backoff timings, notifications, missed-run policy, permission profile) surviving process close/reopen (`NFR-015-03`).

## 5. Contracts

- **Missed-Run Default Policy:** `MissedRunPolicy::RunOnceOnLaunch` (bounded single catch-up when app relaunches past `next_run_at_ms`; safe under clock skew/DST).
- **Local Webhook Contract:** `POST http://127.0.0.1:<port>/hooks/<automation_id>` with optional `X-Idempotency-Key` header for duplicate-trigger suppression (§7 edge case).

## 6. Key decisions (ADR links)

- [ADR-0005 redb schema](../../decisions/ADR-0005-redb-schema-search.md)
- [ADR-0009 sandbox per OS](../../decisions/ADR-0009-sandbox-per-os.md)

## 7. Test strategy

- `TST-015-01` (`AC-015-01`): `crates/axion-services/tests/workflows_m8_acceptance.rs` — exercises all 5 triggers (including real loopback HTTP POST webhook with duplicate-trigger dedup & unavailable trigger queueing `REQ-015-01` §8), runs headless under stored permission profile, and denies + logs any request exceeding the profile or after revocation.
- `TST-015-02` (`AC-015-02`): Executes failing + retrying + succeeding runs, verifies exponential backoff timings (`NFR-015-02`), verifies failing run never blocks sibling automation (`NFR-015-04`), verifies notification-failure in-app persistence (`REQ-015-02` §8), and checks durable history after reopening storage.
- `TST-015-03` (`AC-015-03`): Registers a scheduled automation due in the past (simulating app closed across trigger window), closes and reopens `AxionStore` + engine, runs `reconcile_missed_runs_on_launch`, and verifies `RunOnceOnLaunch` and `SkipMissed` policies execute accurately (including backward clock/DST edge case).

## 8. Fallback implementations and degradation behavior

- `REQ-015-01` §8: Unavailable trigger source queues `QueuedTriggerIntent` and emits a visible reason notification.
- `REQ-015-02` §8: Notification delivery failure persists an unread in-app notification in durable storage shown on next launch.

## 9. Security and threat notes

- Webhook payloads and triggered file/git inputs are untrusted data (`"untrusted_data": true`).
- Headless execution can never escalate beyond its stored `HeadlessPermissionProfile`.

## 10. Rollout, migration, rollback

- Uses existing `TABLE_AUTOMATIONS` & `TABLE_AUTOMATION_RUNS` (`schema v1`, zero migration required).

## 11. Risks and mitigations

- **Duplicate triggers / DST clock jumps:** deduplicated via `idempotency_key` set and monotonic next-run clamping.

## 12. Research references

- [R13 Agent product UX](../../research/findings/R13-agent-product-ux.md) · [R09 Sandboxing & safety](../../research/findings/R09-sandboxing-safety.md).
