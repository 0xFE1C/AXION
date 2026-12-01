# Gate G5 (M1 Chat Core) Report — 2026-12-01

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M1 — Chat core (`004-provider-gateway`, `009-session-workspace-ui`) + approved G5-M0 follow-ups**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46601730067`](https://github.com/0xFE1C/AXION/actions/runs/46601730067) (`701d7cd18e175f68bf3ab9659df699d44b5fb4b6`, **9/9 jobs green across Linux, Windows, and macOS**)

> **Gate rule:** No M2 (`006-agent-runtime`, `008-permissions-sandbox-killswitch`) production feature work starts until the product owner provides written approval of this G5 M1 report.

---

## 1. What Was Completed

All approved G5-M0 follow-ups and all **10 M1 tasks** (`TASK-004-01`..`05`, `TASK-009-01`..`05`) covering **9 requirements** and **15 acceptance criteria** (`AC-004-01`..`10`, `AC-009-01`..`05`) are complete, verified by passing tests across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl):

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **G5-M0 Follow-up** | Appended ratified ADR-0001 Option B License Addendum to [`.specs/constitution.md`](../constitution.md) (Article VI); upgraded `text-muted` across all 9 themes in `ui/theme.slint` to strict `>= 4.5:1` WCAG 2.1 AA normal-text contrast and refreshed all 10 PNG baselines in [`tests/ui_snapshots/`](../../tests/ui_snapshots/) | `a4c17e2` | [`m0-05-contrast-report.md`](evidence/m0-05-contrast-report.md) | DONE |
| **004-provider-gateway** (`TASK-004-01`..`05`) | Authored [`004-provider-gateway/plan.md`](../features/004-provider-gateway/plan.md); implemented capability registry & pre-flight `AC-004-10` guard (`capabilities.rs`), token/cost meter (`"cost unknown"` fallback) + `Retry-After`/`retry-after-ms` + ordered fallback chain (`accounting.rs`), non-mutating cross-provider handoff (`handoff.rs`), `ContentPart::Opaque` (ADR-0006), `DeterministicMockProvider` (`mock.rs`), and full acceptance suite `provider_gateway_acceptance.rs` | `77d158c`, `ee7845c` | [`f004-providers.log`](evidence/m1/f004-providers.log) | DONE |
| **009-session-workspace-ui** (`TASK-009-01`..`05`) | Authored [`009-session-workspace-ui/plan.md`](../features/009-session-workspace-ui/plan.md); added pure zero-I/O `@` mention & `/` slash-command parser (`axion-core::composer`), per-session `SessionUiStateRecord` persistence in `axion-storage`, 7-type virtualized transcript (`text`, collapsible `reasoning`, `tool_call`, `diff`, `approval`, `artifact`, `error`) + paginated fallback, enhanced `UnifiedComposer` (capability badges, `AC-004-10` warning strip, attachments, visible `Alt+V` voice fallback), 7-tab resizable dock (`280px..=720px`) with empty-state guidance, event-sourced 3-provider `ChatSessionController`, and full acceptance suite `session_workspace_acceptance.rs` | `499849e`, `31f6f3f` | [`f009-workspace-ui.log`](evidence/m1/f009-workspace-ui.log), [`m1-three-provider-workbench.png`](evidence/m1/m1-three-provider-workbench.png) | DONE |
| **Cross-OS CI Determinism & `NFR-009-04` Fix** | Serialized `theme_snapshots` mock clock (`Mutex`), optimized Slint CPU software rasterizer crates (`i-slint-core`, `i-slint-renderer-software`, `skrifa`, `swash`, `zeno`) in `dev` profile, synced `Cargo.lock`, switched `tst_009_02` to `ReusedBuffer` dirty-rect repaint, and moved live streaming preview + scrolled-up jump-to-latest pill into non-shifting floating overlays inside `ui/WorkbenchView.slint` | `c04ab1a`, `701d7cd` | [`m1-local-demo.log`](evidence/m1/m1-local-demo.log), [`m1-final-ci.json`](evidence/m1/m1-final-ci.json) | DONE |
| **M1 Exit Verification & G5 Report** | Fresh debug build (`target/debug/axion-app`), full workspace test suite (64/64 passed), 3-OS CI confirmation (9/9 green), and this G5 Gate Report | *(this commit)* | [`m1-local-demo.log`](evidence/m1/m1-local-demo.log), [`m1-final-ci.json`](evidence/m1/m1-final-ci.json) | DONE |

---

## 2. M1 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green)**

Verified on GitHub Actions run [`46601730067`](https://github.com/0xFE1C/AXION/actions/runs/46601730067) (`701d7cd18e175f68bf3ab9659df699d44b5fb4b6`, full JSON record in [`m1-final-ci.json`](evidence/m1/m1-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** | [Job `142484374993`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484374993) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** | [Job `142484374967`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484374967) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** | [Job `142484374706`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484374706) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** | [Job `142484375119`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484375119) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** | [Job `142484375082`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484375082) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** | [Job `142484375281`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484375281) |
| Test (`linux`) | `ubuntu-latest` | **PASS** | [Job `142484375145`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484375145) |
| Test (`windows`) | `windows-latest` | **PASS** | [Job `142484374947`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484374947) |
| Test (`macos`) | `macos-latest` | **PASS** | [Job `142484375305`](https://github.com/0xFE1C/AXION/actions/runs/46601730067/job/142484375305) |

**Local M1 final fresh verification on `701d7cd`** ([`m1-local-demo.log`](evidence/m1/m1-local-demo.log), host: Arch Linux x86_64, AMD Ryzen 5 5600H 6C/12T, 15 GiB RAM — conservative vs A-037 8C/16 GB reference target):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`606M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror` (zero UI, storage, async, or adapter dependencies — `axion-core::composer` added with zero new dependencies).
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `slint`, `image`.
- `cargo test --workspace --no-fail-fast`: **64 passed, 0 failed, 0 ignored** (up from 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 allowed transitive `unmaintained` warnings).

### 2.2 Chat With Three Providers & Restart Persistence (M1 Exit Criterion) — **PASS**

Verified end-to-end by `tst_m1_exit_three_provider_chat_and_restart_persistence` in `crates/axion-app/tests/session_workspace_acceptance.rs` (running on Linux, Windows, and macOS):
- **Three wire adapters exercised in one continuous session without rebuilding history:**
  1. **Turn 1 — OpenAI Responses API** (`WireProtocol::OpenAiResponses`, `openai/gpt-5.4`)
  2. **Turn 2 — Anthropic Messages API** (`WireProtocol::AnthropicMessages`, `anthropic/claude-sonnet-4-5`)
  3. **Turn 3 — Gemini Native `streamGenerateContent`** (`WireProtocol::GeminiNative`, `google/gemini-2.5-pro`)
- **Important scope honesty:** All three provider turns were verified against local loopback HTTP/SSE wire servers using recorded protocol payloads and fake test keys (`MemorySecretStore`). **No live vendor credentials or live vendor endpoints were contacted**; live provider claims remain deferred until S-09 in M3.
- **Event-sourced restart persistence (ADR-0004):** After Turn 3, the `AxionStore` handle is dropped and reopened from disk; `ChatSessionController::restore_session` restores all user/assistant turns, collapsed reasoning summaries, cumulative session usage (`640 in · 151 out`), and `SessionUiStateRecord` (active dock tab `changes`, width `420px`, open state).
- **Visual verification:** Rendered headless software screenshot committed at [`m1-three-provider-workbench.png`](evidence/m1/m1-three-provider-workbench.png) and visually inspected to confirm transcript cards, collapsed reasoning pills, cumulative usage meter, anchored composer, and all 7 dock tabs render without clipping or overlap.

### 2.3 Feature `004-provider-gateway` (`AC-004-01`..`10`) — **PASS (10/10 ACs)**

- **16/16 `axion-providers` tests passing** ([`f004-providers.log`](evidence/m1/f004-providers.log)); all 10 planned tests (`TST-004-01`..`10`) `passing` in [`test-plan.json`](test-plan.json).
- **`NFR-004-01` stream normalization overhead:** measured **`0.00206 ms/event`** (`< 5.0 ms` budget).
- **`AC-004-10` pre-flight guard:** GPT-5.4 Chat Completions requests combining `tools` + non-`Off` reasoning effort are rejected locally with `AXION_ERR_GW_CAPABILITY_MISSING` before touching the network, while GPT-5.4 via Responses API or `ReasoningEffort::Off` succeeds.
- **Capabilities & unknown models (`AC-004-01`..`02`):** Model chips expose context window, tools/vision/reasoning badges; unknown model IDs surface `"unknown"` with a one-click test action flag (`needs_test_action = true`) rather than guessing limits.
- **Accounting, retry, and fallback (`AC-004-04`..`05`):** Token & cost meter reports `"cost unknown"` when pricing is absent (`CostEstimate::Unknown`); `Retry-After` and `retry-after-ms` headers drive bounded retry and ordered fallback across providers (`HTTP 402` spend cap, `429` rate limit, `503`/`529` overloaded).
- **Lossless cross-provider handoff (`AC-004-06`):** `adapt_messages_for_target` preserves the stored transcript and tool calls without mutation, flags lossy image/thinking/opaque degradations inline, and generates a summarized handoff preview when target context is smaller than history.
- **Deterministic mock (`AC-004-09`, `NFR-004-03`):** `DeterministicMockProvider` completes end-to-end scripted tool-call turns and error injection with zero network access.

### 2.4 Feature `009-session-workspace-ui` (`AC-009-01`..`05`) — **PASS (5/5 ACs)**

- **All 5 planned tests (`TST-009-01`..`05`) `passing`** in [`test-plan.json`](test-plan.json) and passing across Linux, Windows, and macOS.
- **7-type virtualized transcript (`AC-009-01`):** Slint `ListView` inside a `vertical-stretch: 1` container renders `text`, collapsible `reasoning` (collapsed by default with inline Expand/Hide), `tool_call`, `diff`, `approval`, `artifact`, and `error` events, plus `virtualization-fallback-paged` (`Load more`) fallback. `TST-009-01` 10k-row test measured `first_paint = 119 ms`, RSS `20.88 → 86.32 MB`.
- **Composer & input latency (`AC-009-02`, `NFR-009-02`):** Pure `@` context mentions (`File`, `Symbol`, `Workspace`) & `/` slash-command suggestions (`axion-core::composer`), attachment chips & drag-drop path inference, model capability badges & `AC-004-10` warning strip, and visible dimmed voice button with explicit unavailable reason & `Alt+V` shortcut fallback. Steady-state keystroke input + dirty-rect repaint measured **`4 ms`** (`< 100 ms` budget, `redrawn = true`).
- **7-tab resizable right dock (`AC-009-03`):** All 7 canonical tabs (`files`, `changes`, `terminal`, `browser`, `emulator`, `tasks`, `artifacts`) with interactive drag splitter clamped to `280px..=720px`, explanatory empty states + setup actions for unconfigured backends, and per-session `redb` persistence (`SessionUiStateRecord`).
- **Scroll-anchor stability (`AC-009-04`, `NFR-009-04`):** Rapid 10k-row scroll renders zero blank frames; moving the live streaming preview & scrolled-up `"Streaming · Jump to latest"` pill into floating overlays inside the transcript viewport (`701d7cd`) eliminated the `~142–153 px` scroll jump detected by CI on all three OSes, yielding `0.0 px` drift while scrolled up.
- **Session restart restoration (`AC-009-05`):** Reopening a persisted session restores active dock tab, dock width, open state, scroll state, and full transcript.

### 2.5 Approved G5-M0 Follow-Ups — **PASS**

- **ADR-0001 Constitution Addendum (`a4c17e2`):** Appended ratified Option B (`Apache-2.0` + `LicenseRef-Slint-Royalty-free-2.0` + `AboutSlint` attribution) to [`.specs/constitution.md`](../constitution.md) Article VI.
- **Strict `>= 4.5:1` WCAG 2.1 AA contrast across all 9 themes (`a4c17e2`):** Raised `text-muted` tokens in 7 themes so every theme (`10` resolved variants) passes `>= 4.5:1` on `bg-canvas`, `bg-surface` (`5.43:1–6.32:1`), and `bg-surface-elevated` (min `4.61:1`). Updated `theme_snapshots.rs` assertion to `>= 4.5:1` and refreshed all 10 PNG baselines ([`m0-05-contrast-report.md`](evidence/m0-05-contrast-report.md)).
- **Theme switch timing (`c04ab1a`):** Serialized `theme_snapshots` (`Mutex`) and optimized Slint's CPU software rasterizer crates in `dev` profile; all 10 theme switches now complete in **36–39 ms** locally (`< 100 ms` budget) and pass cleanly on Linux, Windows, and macOS CI.

---

## 3. Decisions Made & Assumptions Updated

- **[`ADR-0001-license.md`](../decisions/ADR-0001-license.md):** Constitution Article VI synchronized with ratified Option B (`a4c17e2`).
- **[`ADR-0002-crate-layout.md`](../decisions/ADR-0002-crate-layout.md):** Strictly upheld in M1 — `axion-core::composer` has zero I/O or UI dependencies; `core-boundary` CI job remains green.
- **[`ADR-0004-event-sourced-sessions.md`](../decisions/ADR-0004-event-sourced-sessions.md):** `ChatSessionController` persists user/assistant/tool events, cumulative `SessionUsageMeter`, and `SessionUiStateRecord` to `redb` and projects timeline models cleanly across restarts.
- **[`ADR-0006-canonical-message-model.md`](../decisions/ADR-0006-canonical-message-model.md):** `ContentPart::Opaque` and pre-flight capability validation (`AC-004-10`) implemented without silent coercion or transcript mutation.
- **[`ADR-0026-remove-l6-l7.md`](../decisions/ADR-0026-remove-l6-l7.md):** Permanently upheld — zero cookie, `localStorage`, `storageState`, shim, or browser-transport code added; feature `021` remains a removed tombstone.

---

## 4. Risks and Unknowns

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Live provider verification deferred until S-09 (M3)** | Loopback wire servers and recorded fixtures prove adapter framing and gateway logic, but not live vendor wire drift or real OAuth/keychain UX. | Schedule S-09 in M3 with owner-provided test credentials/consent; do not claim any provider green until then. | Engineering |
| **Headless Linux OS keychain availability (`A-017`)** | Hosts without `org.freedesktop.secrets` may fail native keyring access without an encrypted file-vault fallback. | Validate OS keychain + encrypted fallback path during M3 (`005-account-connections`). | Security |
| **6 open R00 §8 baseline defects remain for M2+** | Issues [#1](https://github.com/0xFE1C/AXION/issues/1) (MCP), [#2](https://github.com/0xFE1C/AXION/issues/2) (Codegraph), [#3](https://github.com/0xFE1C/AXION/issues/3) (Browser), [#4](https://github.com/0xFE1C/AXION/issues/4) (Android), [#5](https://github.com/0xFE1C/AXION/issues/5) (iOS), [#6](https://github.com/0xFE1C/AXION/issues/6) (Safety kill switch) remain open by milestone schedule. | Issue `#6` (real process-tree kill switch) is scheduled directly in M2 (`008-permissions-sandbox-killswitch`). | Engineering |
| **7 transitive `unmaintained` RustSec warnings** | Zero known CVEs or unsoundness (`bincode 2.0.1`, `chrono`, `pin-utils`, `ttf-parser`, `zbus` sub-crates via Slint/keyring). | Keep `cargo-audit` active on every CI run; track upstream Slint/keyring releases. | Engineering |
| **GitHub Actions Node 20 deprecation notice** | `actions/checkout@v4` and `actions/upload-artifact@v4` emit a runner warning (forced to Node 24). | Bump to Node 24-native action releases in a small M2 housekeeping commit. | Engineering |

---

## 5. Blocked Capabilities

No M1 exit criterion is blocked. Three non-blocking scope or host deltas are documented below per `AGENTS.md`:

```
Blocked: Local `cargo-deny` and `rustup` execution on the Arch Linux developer host
Tried: Local PATH inspection (`which cargo-deny rustup`); system Arch Linux `rust 1:1.100.0-1` package provides `rustc`/`cargo`/`rustfmt`/`clippy` without `rustup` or `cargo-deny`.
Result: `cargo deny check` cannot run locally without installing external binaries outside the repo.
Ships instead: `cargo-deny` runs on every push/PR in GitHub Actions CI (`taiki-e/install-action@cargo-deny`, verified green on Job 142484375082 in Run 46601730067).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

```
Blocked: Live vendor API smoke verification in M1
Tried: Checked M1 scope rules and S-09 prerequisite (no live credentials or vendor logins permitted prior to S-09).
Result: Live OpenAI, Anthropic, and Google Gemini endpoints were not contacted.
Ships instead: Full three-provider wire-level verification via local loopback HTTP/SSE servers + recorded fixtures + DeterministicMockProvider (`tst_m1_exit_three_provider_chat_and_restart_persistence` and `provider_gateway_acceptance.rs`).
User loses: Live vendor wire-drift confirmation until M3 S-09.
Issue: Scheduled per delivery plan for S-09 in M3 (`005` / `024`).
```

```
Blocked: Local speech-to-text voice dictation inside composer in M1
Tried: Evaluated feature dependency schedule (`019-voice-input` is scheduled for M10).
Result: Voice recording and local Whisper transcription runtime are not yet implemented.
Ships instead: Visible dimmed voice button in `UnifiedComposer` displaying explicit unavailable reason and keyboard shortcut fallback (`Alt+V`) per `REQ-009-02` §8 (no dead-end control).
User loses: Live voice dictation until M10.
Issue: Tracked as Feature `019-voice-input` (M10).
```

---

## 6. Open Questions for the Product Owner

1. **M2 authorization (Gate G5 M1 Sign-off):** Do you approve exiting **M1 — Chat core** and authorizing **M2 — Agent and tools** (`006-agent-runtime` and `008-permissions-sandbox-killswitch`, including closing R00 Issue `#6` real process-tree kill switch)?
   - **Recommended default:** Approve G5 (M1) and authorize M2.
2. **Remaining M0-era `001` / `002` planned tests:** In `backlog.json`, `004` and `009` are now 100% `done` (15/15 planned tests `passing`), while `001-app-shell` and `002-onboarding` still have some non-M0-gate planned tests marked `planned` (e.g., onboarding wizard flow, full command palette). Should we proceed directly to **M2 (`006` + `008`)** per `.specs/plan/milestones.md` or complete remaining `001`/`002` tasks first?
   - **Recommended default:** Proceed directly to **M2 (`006` + `008`)** per the approved milestone ladder so the core agent editing/approval/undo loop lands next.
3. **GitHub Actions Node 20 deprecation cleanup:** May we update `actions/checkout@v4` and `actions/upload-artifact@v4` in `.github/workflows/ci.yml` to Node 24-native versions during M2 housekeeping?
   - **Recommended default:** Yes — eliminates CI deprecation annotations with minimal diff.

---

## 7. Proposed Next Phase

- **Next milestone:** **M2 — Agent and tools** (per [`.specs/plan/milestones.md`](../plan/milestones.md)):
  - **Feature `008-permissions-sandbox-killswitch`** (`TASK-008-01`..`05`): permission tiers (`read-only`, `workspace-write`, `full-access` with escalation & HITL approval prompts), per-OS workspace boundary checks, real OS process-tree termination kill switch (closing GitHub Issue [#6](https://github.com/0xFE1C/AXION/issues/6)), and audit trail.
  - **Feature `006-agent-runtime`** (`TASK-006-01`..`05`): iterative agent execution loop over `AiGateway`, native `fs` / `shell` / `git` tools behind capability-checked ports, transactional pre-mutation checkpoints & atomic undo/rollback, and inline transcript diff + approval UX.
- **M2 exit criteria:** *"Agent edits a repo with approvals; undo restores state"* + 3-OS CI green + G5 (M2) Gate Report.
