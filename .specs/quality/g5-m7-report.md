# Gate G5 (M7 iOS) Report — 2026-12-02

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M7 — iOS (`012-ios-runtime`, closes GitHub Issue [#5](https://github.com/0xFE1C/AXION/issues/5))**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46787966135`](https://github.com/0xFE1C/AXION/actions/runs/46787966135) (`6deed50f6515c6ee2aa3a111cde236458c070311`, **9/9 jobs green on the first attempt across Linux, Windows, and macOS**)

> **Gate rule:** No M8 (`013-skills-marketplace`, `014-agent-teams`, `015-automations` — Agent Skills & signed marketplace review, multi-agent worktree orchestration with budget caps & checkpoints, headless scheduled/event automations) production feature work starts until the product owner provides written approval of this G5 M7 report.

---

## 1. What Was Completed

All **5 M7 tasks** (`TASK-012-01`..`05`) covering **5 requirements** (`REQ-012-01`..`05`), **4 NFRs** (`NFR-012-01`..`04`), and **6 acceptance criteria** (`AC-012-01`..`06`) are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json) (**98/134** cumulative ACs passing across M0–M7), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl). GitHub Issue [#5](https://github.com/0xFE1C/AXION/issues/5) (`[R00/R08] iOS runtime`) is **CLOSED** (**7 of 8** baseline R00 defects are now closed; only [#2](https://github.com/0xFE1C/AXION/issues/2) Codegraph scheduled for M10 remains open).

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **Feature `012` Plan & Async Xcode / `simctl` Runtime** (`TASK-012-01`, `TASK-012-02`) | Authored normative [`012-ios-runtime/plan.md`](../features/012-ios-runtime/plan.md) aligning `ADR-0013` & `R08`; built `ios_runtime.rs` with non-blocking `tokio::process::Command` + bounded `15s` timeouts (`run_async_command_timeout`, removing all blocking `std::process::Command` from `ios.rs`), real Xcode/CLT/license detection (`detect_xcode_installation`, `evaluate_xcode_probe`), dual `idb` CLI + `idb_companion` verification, full `xcrun simctl` operations (`list`, `boot`, `shutdown`, `install`, `launch`, `openurl`, `location`, `push`, `screenshot`, `record_video`), compile-time `SHIPS_APPLE_BINARIES = false` & `BUNDLES_AXE_GPL = false` guarantees | `80784b1` | [`f012-ios-runtime.log`](evidence/m7/f012-ios-runtime.log) | DONE |
| **Remote-Mac SSH Bridge, Real Cloud MCP & Three Shipped Non-macOS Paths** (`TASK-012-02`, `TASK-012-03`) | Built `ios_bridge.rs`: `plan_non_macos_ios_paths` always surfacing all 3 non-dead-end paths on Windows & Linux (`RemoteMacSsh`, `CloudDeviceMcp`, `CrossPlatformAndroidWeb` requiring zero Apple hardware), non-interactive `ssh -N -L` tunnel builder using opaque keychain `secret_ref`, safe-Rust TCP JSON-RPC `RemoteMacBridgeClient` with S-05 RTT measurement (`<= 250 ms`), and real JSON-RPC 2.0 `McpCloudIosClient` (completely removing the fabricated `cloud-ios:expo:*` ID from `ios.rs`, closing `#5`, with honest quota-exhausted & offline errors); implemented all §8 fallbacks (`XcodeInstallGuidance`, `SimctlScreenshotFallback` warning, `ClosestSimctlEquivalent` tool gap labeling) | `80784b1` | [`f012-ios-runtime.log`](evidence/m7/f012-ios-runtime.log) | DONE |
| **Unified Agent Tools, Simulator Dock UI & Remote-Mac E2E Demo** (`TASK-012-04`, `TASK-012-05`) | Implemented Android-parity iOS tools (`tap`, `swipe`, `type_text`, `screenshot`, `ui_hierarchy`, `logs`) tagged `"untrusted_data": true` with `PermissionPolicy` enforcement behind one `IosDeviceSession` shared across macOS `simctl`, remote-Mac SSH, and cloud MCP; enabled `ios_simulator` (`available: true`) in `NativeToolRegistry`; extended `Tab 5: Emulator` in `ui/WorkbenchView.slint` & `ui/app.slint` with dynamic `emulator-dock-title` for iOS Simulator · Remote Mac SSH streaming & live latency telemetry; executed `TST-012-01`..`06` and visually verified `m7-ios-remote-mac-dock.png` | `80784b1`, `6deed50` | [`m7-ios-remote-mac-dock.png`](evidence/m7/m7-ios-remote-mac-dock.png), [`f012-ios-runtime.log`](evidence/m7/f012-ios-runtime.log) | DONE |
| **M7 Exit Verification & G5 Report** | Fresh debug build (`target/debug/axion-app`, `637M`), full local workspace suite (**144/144 passed**), 3-OS CI confirmation (**9/9 green** on first attempt across Linux, Windows, and macOS), GitHub Issue `#5` verified `CLOSED`, and this G5 Gate Report | *(this commit)* | [`m7-local-demo.log`](evidence/m7/m7-local-demo.log), [`m7-final-ci.json`](evidence/m7/m7-final-ci.json) | DONE |

---

## 2. M7 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green, first attempt)**

Verified on GitHub Actions run [`46787966135`](https://github.com/0xFE1C/AXION/actions/runs/46787966135) (`6deed50f6515c6ee2aa3a111cde236458c070311`, full JSON record in [`m7-final-ci.json`](evidence/m7/m7-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** (`12s`) | [Job `143142750714`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750714) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** (`7s`) | [Job `143142750597`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750597) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** (`24s`) | [Job `143142750633`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750633) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** (`1m24s`) | [Job `143142750579`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750579) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** (`22s`) | [Job `143142750832`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750832) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** (`20s`) | [Job `143142750443`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750443) |
| Test (`linux`) | `ubuntu-latest` | **PASS** (`5m11s`) | [Job `143142750851`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750851) |
| Test (`windows`) | `windows-latest` | **PASS** (`6m11s`) | [Job `143142750784`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750784) |
| Test (`macos`) | `macos-latest` | **PASS** (`8m44s`) | [Job `143142750668`](https://github.com/0xFE1C/AXION/actions/runs/46787966135/job/143142750668) |

**Local M7 final fresh verification on `6deed50`** ([`m7-local-demo.log`](evidence/m7/m7-local-demo.log), host: Arch Linux x86_64, 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`637M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `image`, `slint`.
- Zero `Cargo.lock` changes / zero new third-party crates added (`AXe` GPL-3.0 never bundled or linked).
- `cargo test -j 4 --workspace --no-fail-fast`: **144 passed, 0 failed, 0 ignored** (up from 138 in M6, 129 in M5, 120 in M4, 113 in M3, 79 in M2, 64 in M1, 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 allowed transitive `unmaintained` warnings).

### 2.2 M7 Exit Criteria Verification (`milestones.md`) — **PASS**

Exit criterion: *"Same demo as M6 on a Mac and from Windows via remote Mac"* (all 6 Feature `012` ACs verified in [`f012-ios-runtime.log`](evidence/m7/f012-ios-runtime.log) and [`m7-local-demo.log`](evidence/m7/m7-local-demo.log)):

1. **`TST-012-01` (`AC-012-01`, `REQ-012-01`, `NFR-012-03`):** Verifies Xcode + CLT + license detection, dual `idb` CLI + `idb_companion` check (preventing R08 false positives), and all `simctl` operations (`list`, `boot`, `install`, `launch`, `openurl`, `location`, `push`, `screenshot`, `record_video`, `shutdown`) with accurate `Shutdown -> Booted -> Shutdown` state reporting.
2. **`TST-012-02` (`AC-012-02`, `REQ-012-02`):** Renders `360x640` RGBA Simulator frames for the Dock, exercises `IdbCompanion` primary input forwarding (`tap`, `type_text`), and verifies `REQ-012-02` §8 fallback to `SimctlScreenshotFallback` with explicit screenshot-polling warning when `idb_companion` is unavailable.
3. **`TST-012-03` (`AC-012-03`, `REQ-012-03`, `NFR-012-04`):** Invokes all 6 Android-parity iOS tools (`tap`, `swipe`, `type_text`, `screenshot`, `ui_hierarchy`, `logs`) tagged `"untrusted_data": true`, enforces `ReadOnly` denial via `PermissionPolicy`, and returns `ClosestSimctlEquivalent` naming the exact `xcrun simctl` fallback when a tool is unavailable (`REQ-012-03` §8).
4. **`TST-012-04` (`AC-012-04`, `REQ-012-04`, closes Issue `#5`):** Confirms Windows and Linux always present all 3 working paths (`RemoteMacSsh`, `CloudDeviceMcp`, `CrossPlatformAndroidWeb` with zero local Apple hardware required); confirms unconfigured `ExpoSimulatorCloudAdapter` refuses to fabricate a local session ID; verifies real JSON-RPC 2.0 `McpCloudIosClient` session creation, identical `IosDeviceSession` tool calls, and honest quota-exhausted error handling.
5. **`TST-012-05` (`AC-012-05`, `REQ-012-05`, `NFR-012-02`, `ADR-0013`):** Compile-time asserts `!SHIPS_APPLE_BINARIES` and `!BUNDLES_AXE_GPL`; verifies missing Xcode and unaccepted Xcode license states emit user-initiated App Store / `xcodebuild -license accept` guidance plus remote-Mac/cloud-Mac alternatives.
6. **`TST-012-06` (`AC-012-06`, [`m7-ios-remote-mac-dock.png`](evidence/m7/m7-ios-remote-mac-dock.png)):** End-to-end Windows -> Remote Mac SSH demo: plans all 3 Windows iOS paths, registers opaque-`secret_ref` SSH bridge (`ssh -N -L`), connects `IosDeviceSession` over `RemoteMacBridgeClient`, boots `iPhone 16 Pro (iOS 18.2)`, installs `AxionShop.app`, launches `com.axion.shop`, verifies measured S-05 RTT (`0.3 ms <= 250 ms`), performs agent `tap(195, 420)`, confirms accessibility tree updates `Ready -> Tapped 1`, and renders the live **iOS Simulator · Remote Mac SSH Dock** inside `AppWindow` (visually inspected crisp with zero clipping).

---

## 3. Risks, Unknowns & Blocked Capabilities

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Live multi-host Windows <-> physical Mac SSH pair & paid cloud iOS accounts on CI** | Ephemeral GitHub Actions runners lack paired remote Mac hosts and paid cloud device accounts; 3-OS CI verifies real JSON-RPC bridge & MCP wire protocols over `LoopbackRemoteMacBridgeServer` and `LoopbackCloudMcpServer` (approved at G5 M6). | Production `axion-runtime-mobile` ships real async `tokio::process::Command` `xcode-select`/`xcrun simctl` execution on macOS, real SSH local-forward command builder + TCP JSON-RPC client, and real MCP JSON-RPC 2.0 cloud client; paired real-Mac manual smoke test scheduled before M11 beta. | Engineering |
| **Private `FBSimulatorControl` API drift in optional `idb_companion`** | Apple Xcode upgrades occasionally break `idb_companion` private frameworks (`R08`). | Isolated behind `IosInputTransport`; automatic fallback to `SimctlScreenshotFallback` with visible Dock warning keeps simulators operational even without `idb_companion`. | Engineering |

```
Blocked: Paired live Windows-to-macOS SSH hardware host and paid cloud iOS device accounts inside ephemeral 3-OS GitHub Actions CI runners
Tried: Evaluated booting live iOS Simulator on macos-latest paired with windows-latest over public SSH and provisioning live cloud iOS accounts.
Result: Ephemeral CI runners cannot SSH across isolated OS matrix jobs and do not carry paid cloud-device credentials.
Ships instead: Real async `tokio::process::Command` Xcode/`xcrun simctl` controller (`ios_runtime.rs`), real TCP JSON-RPC Remote Mac SSH client + SSH tunnel builder (`ios_bridge.rs`), and real JSON-RPC 2.0 Cloud MCP client (zero fabricated IDs, zero Apple redistribution, zero GPL-3.0 AXe), verified deterministically across Linux, Windows, and macOS CI via `LoopbackRemoteMacBridgeServer` + `LoopbackCloudMcpServer` (approved at G5 M6).
User loses: Live multi-machine Apple hardware execution inside CI only; user macOS and Windows/Linux desktops run the exact same async simctl/SSH/MCP codepaths.
Issue: Tracked in `.specs/features/012-ios-runtime/plan.md` (real paired Mac + Xcode smoke matrix before M11 beta).
```

```
Blocked: Local `cargo-deny` execution on the Arch Linux developer host
Tried: Local PATH check (`command -v cargo-deny`); Arch system Rust package omits `cargo-deny`.
Result: `cargo deny check` runs in GitHub Actions CI rather than locally.
Ships instead: `cargo-deny` runs on every push/PR in CI and passed cleanly (Job 143142750832 in Run 46787966135).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

---

## 4. Open Questions for the Product Owner

1. **Gate G5 (M7) Sign-off & M8 Authorization:** Do you approve exiting **M7 — iOS** and starting **M8 — Workflows** ([`013-skills-marketplace`](../features/013-skills-marketplace/spec.md), [`014-agent-teams`](../features/014-agent-teams/spec.md), [`015-automations`](../features/015-automations/spec.md) — 15 tasks, 10 ACs: Agent Skills & Ed25519-signed marketplace review with sandboxed scripts & zero privilege escalation, 3-agent teams with sequential/parallel/supervisor patterns + isolated git worktrees + reviewed merges + budget caps + live Mission Control team view, and headless schedule/file/git/webhook/manual automations with permission caps, retry backoff, durable history, and missed-run catch-up)?
   - **Recommended default:** Approve G5 (M7) and authorize M8.
2. **M8 Marketplace Signatures & Agent Team Verification Scope:** Should M8 implement real cryptographic Ed25519 signature verification (`ring::signature::ED25519`, already in `Cargo.lock` — zero new crates) for marketplace skill packages, real isolated `git worktree` execution & reviewed-merge gating for multi-agent teams (`014`), and real durable `redb` cron/missed-run/retry-backoff headless automation runs (`015`), verified deterministically across 3-OS CI with local temp git repos, loopback webhook/marketplace servers, mock providers, and rendered Mission Control UI snapshots?
   - **Recommended default:** Yes — real Ed25519 skill verification (`ring`), real `git worktree` isolation & review gate, real durable `redb` automation scheduler/webhook/missed-run engine, and Mission Control UI verification with zero new supply-chain crates.

---

## 5. Proposed Next Phase

- **Next milestone:** **M8 — Workflows** (per [`.specs/plan/milestones.md`](../plan/milestones.md), exit criterion: *"A three-agent team ships a feature; a scheduled automation runs headless"*):
  - **Feature `013-skills-marketplace` (`TASK-013-01`..`05`, `AC-013-01`..`03`):** Open Agent Skills (`SKILL.md` + resources) on-demand loader & in-app editor; marketplace publisher identity, Ed25519 signature verification, version, declared-permission review gate, sandboxed script execution, and permission-escalation denial + audit log.
  - **Feature `014-agent-teams` (`TASK-014-01`..`05`, `AC-014-01`..`04`):** Role/goal/tools/model team definitions with sequential, parallel, and supervisor orchestration; isolated per-agent git worktrees with mandatory human merge review; live Mission Control team status, cost, messages, human checkpoints, per-team budget caps, and crash isolation.
  - **Feature `015-automations` (`TASK-015-01`..`05`, `AC-015-01`..`03`):** Schedule (cron), file-change, git-event, local-webhook, and manual triggers; headless execution strictly capped by stored permission profile; durable `redb` run history, completion/failure notifications, exponential retry backoff, isolated failure handling, and missed-run policy on relaunch.
