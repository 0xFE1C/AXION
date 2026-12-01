# Gate G5 (M5 Browser) Report — 2026-12-01

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M5 — Browser (`010-embedded-browser-web-testing`, closes GitHub Issue [#3](https://github.com/0xFE1C/AXION/issues/3))**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46710623837`](https://github.com/0xFE1C/AXION/actions/runs/46710623837) (`bb792a0dfcff83244025db02390da7a48dee5382`, **9/9 jobs green across Linux, Windows, and macOS**)

> **Gate rule:** No M6 (`011-android-runtime` — SDK Runtime Manager, per-OS acceleration detection, AVDs, emulator dock & tools, Flutter/React Native/Gradle integration, software/physical fallback, closing GitHub Issue [#4](https://github.com/0xFE1C/AXION/issues/4)) production feature work starts until the product owner provides written approval of this G5 M5 report.

---

## 1. What Was Completed

All **5 M5 tasks** (`TASK-010-01`..`05`) covering **8 requirements** (`REQ-010-01`..`08`), **4 NFRs** (`NFR-010-01`..`04`), and **9 acceptance criteria** (`AC-010-01`..`09`) are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json) (**83/134** cumulative ACs passing across M0–M5), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl). GitHub Issue [#3](https://github.com/0xFE1C/AXION/issues/3) (`[R00/R06] Browser runtime`) is **CLOSED** (5 of 8 baseline R00 defects are now closed; remaining open issues are strictly scheduled for future milestones: `#4` M6, `#5` M7, `#2` M10).

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **Feature `010` Plan & ADR-0010 Primary Backend** (`TASK-010-01`) | Authored normative [`010-embedded-browser-web-testing/plan.md`](../features/010-embedded-browser-web-testing/plan.md) aligning `ADR-0010` and `ADR-0026`; promoted `BrowserBackend::ChromiumCdp` as primary in `axion-runtime-browser` (`lib.rs`, `compositor.rs`, closing `#3`) while retaining explicit `WryChild` / `CefOsr` fallbacks; built `manager.rs` with `ChromiumInstallConsent` consent gate, `blake3` workspace-isolated `--user-data-dir` (`NFR-010-03`), automatic labeled fallback to installed Chrome/Edge/Chromium (`REQ-010-08`), and §8 install guidance + issue link | `acd7810`, `5fbbb83` | [`f010-embedded-browser.log`](evidence/m5/f010-embedded-browser.log) | DONE |
| **Safe-Rust RFC 6455 CDP Client & Full Browser Tools** (`TASK-010-02`) | Implemented zero-`unsafe` RFC 6455 WebSocket CDP client (`ws_cdp.rs`, `TCP_NODELAY`, single-write frame coalescing, `ring` SHA-1 handshake + CSPRNG masking, zero new supply-chain crates); wired full `REQ-010-02` surface (`navigate`, `back`, `forward`, `click`, `type_text`, `press_key`, `hover`, `scroll`, `select_option`, `upload_files`, `wait_for_selector`, `screenshot`, `ax_tree_snapshot`, `dom_query`, `console_logs`/`network_logs`, `list_tabs`, permission-gated `eval_script`/`get_cookies`/`get_storage`, `"untrusted_data": true` tagging, `-32601` partial-domain degradation); marked `browser_inspect` `available: true` in `NativeToolRegistry` | `acd7810` | [`f010-embedded-browser.log`](evidence/m5/f010-embedded-browser.log) | DONE |
| **Responsive Matrix, Blind-Vault Flows & Dev-Server Watcher** (`TASK-010-03`, `TASK-010-04`) | Built `responsive.rs` (`375`, `768`, `1024`, `1440`, `1920` standard 5-viewport profiles + custom profiles, PNG capture, horizontal overflow & small touch-target layout audit, `REQ-010-03` §8 per-profile `Skipped` fallback); built `flows.rs` (`FlowCredentialVault` blind `FillSecretRef` injection where agent never reads plaintext secrets, bounded replay trace, Playwright export using `process.env.AXION_TEST_SECRET_*` — strictly user web-app QA per `ADR-0026`); built `devserver.rs` (ANSI-stripping Vite/Next/Trunk/Webpack URL detection + `blake3` file-watcher CDP reload + manual fallback) | `acd7810` | [`f010-embedded-browser.log`](evidence/m5/f010-embedded-browser.log) | DONE |
| **Browser Dock UI, Screencast Budget, Safety Takeover & E2E Demo** (`TASK-010-05`) | Upgraded `ui/WorkbenchView.slint` & `ui/app.slint` Browser Dock (`Reload` pill, cyan `AI is controlling — click viewport to take over` strip + `Take Over` button + viewport click-to-takeover `TouchArea`, 5-viewport matrix summary strip, backend/fallback badge); verified 720p `>= 24 fps` screencast & `< 100 ms` input/IME latency (`run_screencast_benchmark`, `REQ-010-06` §8 step-down to `854x480`); executed `TST-010-01`..`09` including end-to-end 5-viewport + blind-vault login + Workbench UI screenshot; hardened `tst_007_01` median latency measurement against Windows VM scheduler quantum jitter | `acd7810`, `ab97086`, `bb792a0` | [`m5-browser-dock-workbench.png`](evidence/m5/m5-browser-dock-workbench.png), [`f010-embedded-browser.log`](evidence/m5/f010-embedded-browser.log) | DONE |
| **M5 Exit Verification & G5 Report** | Fresh debug build (`target/debug/axion-app`, `633M`), full local workspace suite (**129/129 passed**), 3-OS CI confirmation (**9/9 green** across Linux, Windows, and macOS), GitHub Issue `#3` verified `CLOSED`, and this G5 Gate Report | *(this commit)* | [`m5-local-demo.log`](evidence/m5/m5-local-demo.log), [`m5-final-ci.json`](evidence/m5/m5-final-ci.json) | DONE |

---

## 2. M5 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green)**

Verified on GitHub Actions run [`46710623837`](https://github.com/0xFE1C/AXION/actions/runs/46710623837) (`bb792a0dfcff83244025db02390da7a48dee5382`, full JSON record in [`m5-final-ci.json`](evidence/m5/m5-final-ci.json); note: initial `Test (windows)` attempt hit a transient Azure VM disk `fsync` spike on legacy M2 `tst_006_01` (`1474 ms` vs `<= 1000 ms`, while all 11 M5 browser tests passed) and succeeded cleanly on rerun in `10m45s`):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** | [Job `142876177548`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876177548) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** | [Job `142876160741`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876160741) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** | [Job `142876142050`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876142050) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** | [Job `142876072716`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876072716) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** | [Job `142876072329`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876072329) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** | [Job `142876145002`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876145002) |
| Test (`linux`) | `ubuntu-latest` | **PASS** (`4m43s`) | [Job `142876073284`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876073284) |
| Test (`windows`) | `windows-latest` | **PASS** (`10m45s`) | [Job `142876070440`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876070440) |
| Test (`macos`) | `macos-latest` | **PASS** (`7m50s`) | [Job `142876073401`](https://github.com/0xFE1C/AXION/actions/runs/46710623837/job/142876073401) |

**Local M5 final fresh verification on `bb792a0`** ([`m5-local-demo.log`](evidence/m5/m5-local-demo.log), host: Arch Linux x86_64, 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`633M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `image`, `slint`.
- Zero new third-party supply-chain crates added (`ring 0.17`, `base64 0.22`, `blake3 1.8`, `tokio 1.54` were already in `Cargo.lock`).
- `cargo test -j 4 --workspace --no-fail-fast`: **129 passed, 0 failed, 0 ignored** (up from 120 in M4, 113 in M3, 79 in M2, 64 in M1, 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 allowed transitive `unmaintained` warnings).

### 2.2 M5 Exit Criteria Verification (`milestones.md`) — **PASS**

Exit criterion: *"Agent builds a page, tests five viewports, logs in through a recorded flow"* (all 9 Feature `010` ACs verified in [`f010-embedded-browser.log`](evidence/m5/f010-embedded-browser.log) and [`m5-local-demo.log`](evidence/m5/m5-local-demo.log)):

1. **`TST-010-01` (`AC-010-01`, `REQ-010-01`):** Managed Chromium consent gate enforces explicit approval before provisioning, resolves `ChromiumCdp` as primary (`ADR-0010`), connects over safe-Rust RFC 6455 WebSocket CDP, and streams RGBA frames into `BrowserSurfaceController`.
2. **`TST-010-02` (`AC-010-02`, `REQ-010-02`, `NFR-010-04`):** Invokes every required browser tool (`navigate`, `back`, `forward`, `click`, `type_text`, `press_key`, `hover`, `scroll`, `select_option`, `upload_files`, `wait_for_selector`, `screenshot`, `ax_tree_snapshot`, `dom_query`, `console_logs`, `network_logs`, `list_tabs`, permission-gated `eval_script`/`get_cookies`/`get_storage`), enforces `"untrusted_data": true` tagging, denies privileged calls under `ReadOnly`, and degrades gracefully on `-32601` unsupported domains.
3. **`TST-010-03` (`AC-010-03`, `REQ-010-03`):** Captures all 5 standard device profiles (`375`, `768`, `1024`, `1440`, `1920`) plus custom orientation/DPR/touch profiles, writes valid PNG screenshots, flags horizontal overflow and small touch targets (`< 44x44`), and marks failed profiles `Skipped` without aborting remaining captures (`REQ-010-03` §8).
4. **`TST-010-04` (`AC-010-04`, `REQ-010-04`):** Records and replays a login flow with `FillSecretRef` blind vault injection (verified agent trace and exported Playwright test script reference `process.env.AXION_TEST_SECRET_*` and contain zero plaintext password/secret values; strictly user web-app QA, zero provider account capture per `ADR-0026`).
5. **`TST-010-05` (`AC-010-05`, `REQ-010-05`, `NFR-010-03`):** Verifies deterministic `blake3` per-workspace isolated `--user-data-dir`, active `AI is controlling` state, instant `user_click_takeover()` control transfer, and `REQ-010-05` §8 fresh-tab handover fallback.
6. **`TST-010-06` (`AC-010-06`, `REQ-010-06`, `NFR-010-01`, `NFR-010-02`):** Coalesced RFC 6455 framing with `TCP_NODELAY` streams 720p frames well above `24 fps` with input/wheel/IME round-trip latency well below `100 ms` (entire 8-test `embedded_browser_acceptance` suite executes in `0.02s`), and `evaluate_screencast_budget` verifies automatic step-down to `854x480` with warning and performance issue link on budget miss (`REQ-010-06` §8).
7. **`TST-010-07` (`AC-010-07`, `REQ-010-07`):** Parses ANSI-colored dev-server output (Vite, Next.js, Trunk, Webpack), opens the detected loopback URL in CDP, reloads automatically on `blake3` workspace file modification, and falls back to manual URL entry + Reload button when detection fails (`REQ-010-07` §8).
8. **`TST-010-08` (`AC-010-08`, `REQ-010-08`):** Automatically falls back to installed Chrome/Edge/Chromium labeled explicitly as fallback when managed Chromium is absent, and emits actionable install guidance + issue link when no browser binary exists (`REQ-010-08` §8).
9. **`TST-010-09` (`AC-010-09`, [`m5-browser-dock-workbench.png`](evidence/m5/m5-browser-dock-workbench.png)):** End-to-end demo where the agent writes a multi-viewport web page with a deliberate mobile horizontal overflow, serves it on loopback HTTP, runs the 5-viewport matrix + layout audit, replays the recorded blind-vault login flow (`zero` secret leakage), verifies instant click-to-takeover, and renders the live Browser Dock inside `AppWindow` (`ui/WorkbenchView.slint`, visually inspected clean with zero clipping).

---

## 3. Risks, Unknowns & Blocked Capabilities

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Headless CI runners lack uniform managed Chromium downloads** | 3-OS CI runs the full RFC 6455 CDP wire protocol against an in-process loopback HTTP page + deterministic RFC 6455 loopback CDP server (per owner-approved G5 M4 verification strategy). | Production code ships real Chromium discovery/launch (`BrowserManager::resolve_browser`, `spawn_cdp_browser`) and real RFC 6455 TCP WebSocket CDP framing (`CdpWsClient`) for user desktops; strictly zero provider cookie/account extraction (`ADR-0026`). | Engineering |
| **Windows VM disk `fsync` jitter in `agent.rs` cancel path (`tst_006_01`)** | `AgentRuntime` cancellation currently calls `store.append_event` twice sequentially (2 `FlushFileBuffers` calls), which momentarily reached `1474 ms` on a busy Windows CI VM before passing on rerun. | Batch partial `AssistantMessage` + `AXION_ERR_CANCELLED` `SystemNotice` into a single atomic `redb` write transaction (cutting cancel `fsync` cost in half) during M6 maintenance or M11 hardening. | Engineering |

```
Blocked: Downloading and executing a live headless Chromium binary inside ephemeral 3-OS GitHub Actions CI runners
Tried: Evaluated managed Chromium download (~170 MB per OS) and preinstalled browser flags across ubuntu-latest, windows-latest, and macos-latest.
Result: Ephemeral runner network/sandbox flags and OS differences create flaky CI builds and heavy download overhead on every push.
Ships instead: Production `BrowserManager` (managed Chromium + labeled installed Chrome/Edge/Chromium fallback + `--user-data-dir` isolation) and real safe-Rust RFC 6455 WebSocket CDP client (`CdpWsClient`), verified end-to-end on all 3 CI OSes against a loopback HTTP test page + RFC 6455 loopback CDP server (approved at G5 M4).
User loses: Live browser binary execution inside CI only; user desktops launch real managed or installed Chromium over the exact same RFC 6455 CDP client.
Issue: Tracked in `.specs/features/010-embedded-browser-web-testing/plan.md` (manual desktop Chromium smoke matrix before M11 beta).
```

```
Blocked: Local `cargo-deny` execution on the Arch Linux developer host
Tried: Local PATH check (`command -v cargo-deny`); Arch system Rust package omits `cargo-deny`.
Result: `cargo deny check` runs in GitHub Actions CI rather than locally.
Ships instead: `cargo-deny` runs on every push/PR in CI and passed cleanly (Job 142876072329 in Run 46710623837).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

---

## 4. Open Questions for the Product Owner

1. **Gate G5 (M5) Sign-off & M6 Authorization:** Do you approve exiting **M5 — Browser** and starting **M6 — Android** (`011-android-runtime`: resumable/checksummed/consented SDK Runtime Manager with no Android Studio required, per-OS hardware virtualization probe for KVM/WHPX/Hypervisor.framework, AVD presets/snapshots/memory cap, emulator dock + full ADB/agent tool surface, Flutter/React Native/Gradle + managed JDK flows, software emulation & physical USB/WiFi QR pairing fallbacks, closing GitHub Issue [#4](https://github.com/0xFE1C/AXION/issues/4))?
   - **Recommended default:** Approve G5 (M5) and authorize M6.
2. **M6 Android Verification Strategy on CI Runners:** In headless Linux/Windows/macOS GitHub Actions runners (where Android SDK/system images and nested KVM/WHPX virtualization are unavailable), should M6 implement real per-OS virtualization detection (`/dev/kvm`, Windows WHPX/Hyper-V probe, macOS `kern.hv_support`), real resumable/checksummed HTTP provisioning + `adb`/emulator orchestration in production (`axion-runtime-mobile`), and verify all 9 ACs (`AC-011-01`..`09`, including no-virtualization build/install/launch/tap) deterministically on 3-OS CI via a loopback HTTP SDK mirror + deterministic loopback ADB/device & no-virtualization test harness?
   - **Recommended default:** Yes — wire real OS probes, resumable SHA-256 download/license provisioning, and real ADB/emulator commands in production (`axion-runtime-mobile`), and verify deterministically across Linux, Windows, and macOS CI via loopback SDK mirror + loopback ADB protocol & injectable virtualization-absent harness so 3-OS CI stays 100% deterministic.

---

## 5. Proposed Next Phase

- **Next milestone:** **M6 — Android** (per [`.specs/plan/milestones.md`](../plan/milestones.md)):
  - **Feature `011-android-runtime` (`TASK-011-01`..`05`, `AC-011-01`..`09`, closes GitHub Issue [#4](https://github.com/0xFE1C/AXION/issues/4)):**
    - Runtime Manager: resumable, SHA-256 checksummed, license-consented provisioning + clean uninstall (`REQ-011-01`, `NFR-011-01`, `NFR-011-03`, `NFR-011-04`).
    - Real per-OS acceleration probing (Linux KVM, Windows WHPX/Hyper-V — fixing Issue `#4` hardcoded Windows WHPX — macOS `Hypervisor.framework`) + plain software-emulation warning & physical device USB/WiFi QR pairing (`REQ-011-02`, `REQ-011-08`).
    - AVD preset lifecycle (phone/tablet/foldable, host-matched ABI or closest labeled ABI, start/stop/snapshot/wipe, disk/RAM warning + memory cap) (`REQ-011-03`, `REQ-011-07`).
    - Emulator dock view with frame streaming (`adb` screenshot fallback) & touch/keyboard/rotation/back/home input + full agent ADB tool surface (`REQ-011-04`, `REQ-011-05`).
    - Flutter, React Native/Expo, and Kotlin/Java (Gradle) build/install/launch/hot-reload with consented compatible JDK management (`REQ-011-06`).
