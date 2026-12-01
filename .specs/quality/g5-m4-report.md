# Gate G5 (M4 Degradation and Sandbox) Report — 2026-12-01

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M4 — Degradation and sandbox (`023-degradation-continuity` + per-OS `ADR-0009` sandbox hardening & S-06 escape suite)**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46687537033`](https://github.com/0xFE1C/AXION/actions/runs/46687537033) (`9e961054ae2de68fccc05a648931cd3a7e7f327e`, **9/9 jobs green across Linux, Windows, and macOS**)

> **Gate rule:** No M5 (`010-embedded-browser` — Chromium manager, CDP tools, dock view, responsive matrix, flow recording, installed-browser fallback, closing GitHub Issue [#3](https://github.com/0xFE1C/AXION/issues/3)) production feature work starts until the product owner provides written approval of this G5 M4 report.

---

## 1. What Was Completed

All **5 M4 tasks** (`TASK-023-01`..`05`) covering **4 requirements** and **5 acceptance criteria** (`AC-023-01`..`05`) plus cross-OS `ADR-0009` sandbox hardening (`S-06`) are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json) (**74/134** cumulative ACs passing across M0–M4), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl):

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **023-degradation-continuity** (`TASK-023-01`..`05`) | Authored normative [`023-degradation-continuity/plan.md`](../features/023-degradation-continuity/plan.md); implemented durable `redb`-persisted `TurnQueue` with `idempotency_key` deduplication, restart survival, exponential backoff (`NFR-023-02`), and zero dropped turns (`NFR-023-01`); built `probe_local_ollama` (`http://127.0.0.1:11434` production auto-detect + `HostHardwareInfo` OOM guard) & `execute_local_continuation` (`[Degraded · Local model: ...]`); built `switch_session_mid_flight` preserving transcript/tool history/checkpoints while preserving verbatim originals in `redb` on lossy conversion (`REQ-023-02` §8); built `execute_offline_aware_tool` running File, Document, Git, and Terminal tools strictly offline with zero network calls (`NFR-023-04`) while durably queueing network tools (`REQ-023-03` §8); built `retry_queued_turns_on_reconnect` with backoff, 7-step diagnostics on expired credentials, and user notifications (`AC-023-04`); wired sleek visible Degradation & Continuity Banner in `ui/WorkbenchView.slint` & `ui/app.slint` (`NFR-023-03`) | `a10bf0f`, `9e96105` | [`f023-degradation-continuity.log`](evidence/m4/f023-degradation-continuity.log), [`m4-degradation-continuity-workbench.png`](evidence/m4/m4-degradation-continuity-workbench.png) | DONE |
| **Per-OS `ADR-0009` Sandbox Hardening & S-06 Escape Suite** | Hardened `SandboxedExecutor` (`crates/axion-services/src/sandbox.rs`) across all 3 OSes while keeping `unsafe_code = "deny"`: RAII ephemeral isolated `HOME`/`USERPROFILE`/`XDG_CONFIG_HOME`/`APPDATA`/`TMPDIR`/`TEMP` per shell run (zero workspace Git pollution), expanded 13-variable secret env scrubbing, real Linux `PR_SET_NO_NEW_PRIVS` (`setpriv --no-new-privs`) + `unshare -rn`, real macOS best-effort Seatbelt (`/usr/bin/sandbox-exec -p "(version 1)(allow default)(deny network*)"`) honestly labeled `Partial`, and Windows PowerShell/cmd downloader & credential path blocking (`Invoke-WebRequest`, `certutil`, `bitsadmin`, `%USERPROFILE%\.ssh`, `%APPDATA%`); added cross-OS S-06 suite (`sandbox_escape_hardening.rs`) | `a10bf0f` | [`s06-sandbox-hardening.log`](evidence/m4/s06-sandbox-hardening.log) | DONE |
| **M4 Exit Verification & G5 Report** | Fresh debug build (`target/debug/axion-app`, `630M`), full local workspace suite (**120/120 passed**), 3-OS CI confirmation (**9/9 green** across Linux, Windows, and macOS), and this G5 Gate Report | *(this commit)* | [`m4-local-demo.log`](evidence/m4/m4-local-demo.log), [`m4-final-ci.json`](evidence/m4/m4-final-ci.json) | DONE |

---

## 2. M4 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green)**

Verified on GitHub Actions run [`46687537033`](https://github.com/0xFE1C/AXION/actions/runs/46687537033) (`9e961054ae2de68fccc05a648931cd3a7e7f327e`, full JSON record in [`m4-final-ci.json`](evidence/m4/m4-final-ci.json); note: initial `Test (macos)` attempt was cancelled by GitHub runner queue before starting any step and succeeded on clean rerun in `7m27s`):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** | [Job `142798503193`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798503193) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** | [Job `142798514024`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798514024) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** | [Job `142798528369`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798528369) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** | [Job `142798529843`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798529843) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** | [Job `142798442458`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798442458) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** | [Job `142798533298`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798533298) |
| Test (`linux`) | `ubuntu-latest` | **PASS** | [Job `142798441624`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798441624) |
| Test (`windows`) | `windows-latest` | **PASS** | [Job `142798443247`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798443247) |
| Test (`macos`) | `macos-latest` | **PASS** | [Job `142798440166`](https://github.com/0xFE1C/AXION/actions/runs/46687537033/job/142798440166) |

**Local M4 final fresh verification on `9e96105`** ([`m4-local-demo.log`](evidence/m4/m4-local-demo.log), host: Arch Linux x86_64, 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`630M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `slint`, `image`.
- `cargo test --workspace --no-fail-fast`: **120 passed, 0 failed, 0 ignored** (up from 113 in M3, 79 in M2, 64 in M1, 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 allowed transitive `unmaintained` warnings).

### 2.2 M4 Exit Criteria Verification (`milestones.md`) — **PASS**

1. **Network pull mid-turn queues and resolves (`AC-023-01`..`05`, [`f023-degradation-continuity.log`](evidence/m4/f023-degradation-continuity.log)):**
   - **`TST-023-01` (`AC-023-01`):** Durable `TurnQueue` persists turns in `redb` across database close/reopen, deduplicates by `idempotency_key`, redacts embedded secrets, probes loopback Ollama (`qwen2.5-coder:7b`), guards against low-RAM OOM (`HardwareInsufficient`), and provides setup guidance when unconfigured (`REQ-023-01` §8) without dropping the queue.
   - **`TST-023-02` (`AC-023-02`):** Mid-session switch preserves transcript events, tool invocation/result history, and `WorkspaceCheckpointManager` snapshots; explicitly marks lossy vision/thinking/opaque conversions (`LOSSY_HANDOFF_MARKED`) and preserves verbatim original JSON in `redb` (`REQ-023-02` §8).
   - **`TST-023-03` (`AC-023-03`, `NFR-023-04`):** Under strict zero-network empty-egress sandbox in `ConnectivityState::Offline`, File (`fs_read`), Document (`document_read`), Git (`git_status`), and Terminal (`shell_exec`) tools all execute cleanly with zero network calls, while network-dependent `http_fetch` returns an explicit offline state and queues durably (`REQ-023-03` §8).
   - **`TST-023-04` (`AC-023-04`, `NFR-023-02`):** Reconnect retry with expired credentials (`HTTP 401`) keeps the turn queued, escalates exponential backoff (`500 ms -> 1000 ms`), attaches 7-step diagnostics (`expiry`), defers inside the backoff window, and completes automatically with user notification once restored.
   - **`TST-023-05` (`AC-023-05`, [`m4-degradation-continuity-workbench.png`](evidence/m4/m4-degradation-continuity-workbench.png)):** End-to-end TCP drop mid-turn queues turn, continues visibly via local Ollama (`[Degraded · Local model: qwen2.5-coder:7b]`), renders the sleek Workbench Degradation Banner (`Continue (qwen2.5-coder:7b)` / `Retry Queued` / `Switch Back`), and completes the queued remote turn upon reconnect leaving all 3 transcript entries intact.
2. **Escape attempts blocked across Linux, Windows, and macOS (`ADR-0009`, `S-06`, [`s06-sandbox-hardening.log`](evidence/m4/s06-sandbox-hardening.log)):**
   - `s06_sandbox_isolates_home_scrubs_secrets_and_enforces_os_hardening` verifies isolated ephemeral `HOME`/`USERPROFILE` (`axion-sbx-*`, zero workspace dirt), real Linux `NoNewPrivs: 1` (`setpriv --no-new-privs`) + `unshare -rn`, and real macOS Seatbelt `/usr/bin/sandbox-exec` deny-network confinement on `macos-latest` CI.
   - `s06_expanded_cross_os_escape_attempts_blocked_and_audited_redacted` + `tst_008_05` verify traversal, symlink escape, sensitive host paths (`/etc/passwd`, `%USERPROFILE%\.ssh`, `%APPDATA%`), raw sockets (`nc`), and Windows downloaders (`Invoke-WebRequest`, `certutil`, `bitsadmin`) are all blocked and logged with zero plaintext secret leakage.

---

## 3. Risks, Unknowns & Blocked Capabilities

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Signed macOS App Sandbox helper & packaged Windows AppContainer** | Under `unsafe_code = "deny"` and unpacked debug builds, macOS runs best-effort Seatbelt (`Partial`) and Windows runs isolated `USERPROFILE`/downloader/egress policy + `taskkill /T /F` (`Partial`). | UI honestly displays exact host guarantee (`NFR-008-04`); signed OS helpers/manifests package in M11 (`020-packaging-updates-release`). | Security / Release |
| **CI runners lack Ollama/GPU hardware** | Local-model continuation is verified in CI against a loopback Ollama-compatible server + injectable hardware probe (approved at G5 M3). | Production code defaults to real `http://127.0.0.1:11434` Ollama auto-detection and real `/proc/meminfo` RAM probing. | Engineering |

```
Blocked: Signed macOS App Sandbox helper & packaged Windows AppContainer enforcement before M11 packaging
Tried: Applied safe-Rust (`unsafe_code = "deny"`) per-OS confinement across Linux, macOS, and Windows (unshare -rn, setpriv --no-new-privs, macOS Seatbelt deny-network, isolated ephemeral HOME/USERPROFILE/TMPDIR, egress & downloader blocking, tree kills).
Result: Full Apple App Sandbox entitlements and Windows MSIX/AppContainer SIDs require code-signed OS bundles produced in M11.
Ships instead: Enforced Linux sandbox (`Landlock + no_new_privs + netns + isolated HOME/egress`), honest `Partial` macOS Seatbelt deny-network + isolated HOME, and honest `Partial` Windows isolated USERPROFILE + downloader blocking + `taskkill /T /F` tree kill — all verified across 3-OS CI.
User loses: Signed OS-bundle App Sandbox / AppContainer isolation until M11 installers.
Issue: Tracked in ADR-0009 and M11 release packaging checklist (`020`).
```

```
Blocked: Local `cargo-deny` execution on the Arch Linux developer host
Tried: Local PATH check (`command -v cargo-deny`); Arch system Rust package omits `cargo-deny`.
Result: `cargo deny check` runs in GitHub Actions CI rather than locally.
Ships instead: `cargo-deny` runs on every push/PR in CI and passed cleanly (Job 142798442458 in Run 46687537033).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

---

## 4. Open Questions for the Product Owner

1. **Gate G5 (M4) Sign-off & M5 Authorization:** Do you approve exiting **M4 — Degradation and sandbox** and starting **M5 — Browser** (`010-embedded-browser`: Chromium manager, real CDP WebSocket tool execution replacing the M0 stub & closing GitHub Issue [#3](https://github.com/0xFE1C/AXION/issues/3), browser dock view, 5-viewport responsive matrix, flow recording/replay, and installed-browser fallback)?
   - **Recommended default:** Approve G5 (M4) and authorize M5.
2. **M5 Browser Verification Strategy on CI Runners:** In headless Linux/Windows/macOS GitHub Actions runners (where Chromium availability/flags vary), should M5 wire real Chromium discovery + real CDP WebSocket client in production (`axion-runtime-browser`) and verify the full CDP tool loop, 5-viewport responsive matrix, DOM inspection, click-to-edit element picker, and recorded login flow deterministically against a local loopback HTTP test page + real Chromium if present OR an in-process deterministic CDP mock server fallback in CI?
   - **Recommended default:** Yes — implement full real Chromium discovery/launch + real CDP WebSocket client (zero cookie/account capture per ADR-0026!) and verify deterministically on all 3 CI OSes via loopback test server + real Chromium / deterministic CDP protocol test harness so 3-OS CI stays 100% reliable.

---

## 5. Proposed Next Phase

- **Next milestone:** **M5 — Browser** (per [`.specs/plan/milestones.md`](../plan/milestones.md)):
  - **Feature `010-embedded-browser` (`TASK-010-01`..`05`, `AC-010-01`..`09`, closes GitHub Issue [#3](https://github.com/0xFE1C/AXION/issues/3)):**
    - Chromium binary discovery/manager + installed-browser fallback (`REQ-010-01`).
    - Real CDP WebSocket client & browser tools (`navigate`, `screenshot`, `dom_inspect`, `click`, `type`, `console_logs`, `network_logs`, `eval_js`) strictly bounded by permissions & egress allowlist (`REQ-010-02`, `REQ-010-07`).
    - Workbench Browser Dock view + element click-to-edit picker (`REQ-010-03`, `REQ-010-04`).
    - Five-viewport responsive test matrix (`375px`, `768px`, `1024px`, `1440px`, `1920px`) (`REQ-010-05`).
    - Deterministic flow recorder & replay for site testing (strictly for user web-app QA — **never** provider account/cookie extraction per `ADR-0026`) (`REQ-010-06`).
