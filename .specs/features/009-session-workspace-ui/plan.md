# Plan - Feature 009 - Session workspace UI

Status: **Implementing (M1 — authorized after G5-M0 approval, 2026-12-01)**
Milestone: M1 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md)

## 1. Summary and approach

Feature 009 turns the split-pane Workbench into a full chat-core workspace backed by event-sourced
`redb` persistence and the Feature 004 multi-provider gateway:
1. **Virtualized 7-type transcript (`REQ-009-01`, `AC-009-01`, `AC-009-04`, `NFR-009-01`, `NFR-009-04`):**
   Slint `ListView` in `ui/WorkbenchView.slint` renders `text`, collapsible `reasoning`, `tool_call`,
   `diff`, `approval`, `artifact`, and `error` entries at 10,000+ rows without flicker. Streaming
   updates preserve scroll offset when the operator is scrolled up, and only auto-follow when
   anchored at the bottom. A paginated `"Load more"` fallback mode is wired for constrained cases.
2. **Full composer (`REQ-009-02`, `AC-009-02`, `NFR-009-02`):**
   Pure `@` context mention and `/` slash-command parser in `axion-core::composer`, interactive
   suggestion strip, attachment chip bar with drag-and-drop & remove callbacks, visible voice action
   with explicit unavailable reason & keyboard path until M10, and live Mode, Permission, and Model
   chips displaying Feature 004 capability badges and `AC-004-10` warnings.
3. **7-tab resizable persistent right dock (`REQ-009-03`, `AC-009-03`, `AC-009-05`, `NFR-009-03`):**
   `Files`, `Changes`, `Terminal`, `Browser`, `Emulator`, `Tasks`, and `Artifacts` tabs with a
   draggable splitter (`280px..=720px`), explanatory empty states + setup actions for unconfigured
   backends, and per-session `SessionUiStateRecord` persistence in `redb`.
4. **End-to-end event-sourced multi-provider chat (`M1 Exit`):**
   `axion_services::chat::ChatSessionController` streams turns from OpenAI, Anthropic, Gemini,
   Ollama, or `DeterministicMockProvider`, projects live deltas into the transcript, persists every
   event & dock preference to `redb`, and restores the full session cleanly across restarts.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | Yes | Event-sourced local sessions, transparent reasoning/tool/usage/cost visibility. |
| II Architecture | Yes | Pure composer parser in `axion-core`; UI in `axion-ui`; persistence in `axion-storage`; chat controller in `axion-services`; composition in `axion-app`. |
| III Security | Yes | No secrets in transcript or dock state; approvals and errors clearly separated from untrusted output. |
| IV Connectivity | Yes | Swaps across three+ providers mid-session via Feature 004 without rebuilding transcripts. |
| V Quality | Yes | Automated tests cover `AC-009-01`..`AC-009-05`, `NFR-009-01`..`04`, and M1 3-provider restart exit demo. |
| VI Supply chain | Yes | Zero new external dependencies. |
| VII UX | Yes | Every unavailable surface (voice, unconfigured dock tabs) shows a clear reason and action path. |
| VIII Governance | Yes | Plan, tasks, code, tests, test-plan, and ledger updated together. |

## 3. Architecture and components

- `crates/axion-core/src/composer.rs`: Pure `@` mention, `/` command, and attachment parser (zero I/O).
- `crates/axion-storage/src/{schema.rs,store.rs}`: `SessionUiStateRecord` persistence per session (`save_session_ui_state`, `get_session_ui_state`).
- `ui/components/composer.slint`: Dynamic capability chips, `@`/`/` suggestions, attachment strip, drag-drop hook, voice status fallback.
- `ui/WorkbenchView.slint` & `ui/app.slint`: 7-type virtualized transcript, scroll-anchor preservation, 7-tab resizable right dock (`files`, `changes`, `terminal`, `browser`, `emulator`, `tasks`, `artifacts`).
- `crates/axion-services/src/chat.rs`: Event-sourced `ChatSessionController` orchestrating multi-provider streaming turns, usage/cost meters, mid-session provider switches, and restart recovery.
- `crates/axion-app/src/main.rs`: Wires composer submits, dock persistence, and session restoration.

## 4. Data model and storage

`SessionUiStateRecord` persists per `session_id` inside `TABLE_META` (`"session_ui_state:<hex>"`)
using `Envelope<SessionUiStateRecord>` (`postcard` + `blake3`), preserving schema v1 compatibility.
Transcript events persist in `TABLE_EVENTS` and `TABLE_MESSAGE_VIEWS`. See [data-model.md](data-model.md).

## 5. Contracts

- `axion_core::composer::parse_composer_input(input)` / `suggest_slash_commands` / `suggest_context_mentions`.
- `AxionStore::save_session_ui_state(&SessionUiStateRecord)` / `get_session_ui_state(IdBytes)`.
- `ChatSessionController::send_turn(...)` / `switch_provider_and_model(...)` / `restore_session(...)`.

## 6. Key decisions (ADR links)

- [ADR-0002 crate layout](../../decisions/ADR-0002-crate-layout.md)
- [ADR-0003 async runtime & Slint threading](../../decisions/ADR-0003-async-runtime-slint-threading.md)
- [ADR-0004 event-sourced sessions](../../decisions/ADR-0004-event-sourced-sessions.md)
- [ADR-0005 redb schema & search](../../decisions/ADR-0005-redb-schema-search.md)
- [ADR-0006 canonical message model](../../decisions/ADR-0006-canonical-message-model.md)

## 7. Test strategy

- `crates/axion-app/tests/transcript_virtualization.rs`: `TST-009-01` (10k rows, memory, virtualized scroll).
- `crates/axion-app/tests/session_workspace_acceptance.rs`: `TST-009-02` (composer `@`, `/`, attachments, drag-drop, voice fallback, 3 chips, `< 100 ms` input latency), `TST-009-03` (all 7 dock tabs, resize bounds, empty-state setup actions, per-session persistence), `TST-009-04` (10k rapid scroll frame budget + zero flicker + scroll-anchor preserved while streaming), `TST-009-05` (full restart restoration of dock tab, dock width, and transcript), plus `tst_m1_exit_three_provider_chat_and_restart_persistence` (3-provider streaming chat + restart durability).

## 8. Fallback implementations and degradation behavior

| Requirement | Implemented fallback / blocked path |
| --- | --- |
| REQ-009-01 | `virtualization-fallback-paged` toggle exposes a `"Load more messages"` button with limitation notice. |
| REQ-009-02 | Voice button stays visible with explicit reason (`"Voice input installs in M10..."`) and keyboard path; attachments work via button, drag-drop, and `@` keyboard path. |
| REQ-009-03 | Unconfigured dock tab backends render an explanatory empty state card with a setup/configure action. |

## 9. Security and threat notes

Streaming output renders strictly as plain text/data in Slint views (never interpreted as commands or
elevated actions); secrets never enter `SessionUiStateRecord` or `TimelineEntryModel`.

## 10. Rollout, migration, rollback

Additive metadata key in `TABLE_META`; backward compatible with existing `redb` v1 files.

## 11. Risks and mitigations

- **Slint `ListView` variable-height estimate:** `ensure-row-visible` is exposed alongside scroll-pin state so bottom-anchoring stays accurate across variable-height cards.

## 12. Research references

- [R05 — Slint at scale](../../research/findings/R05-slint-at-scale.md)
- [Spike S-01](../../plan/spikes/S-01.md)
