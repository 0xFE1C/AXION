# Gate G5 (M6 Android) Report — 2026-12-02

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M6 — Android (`011-android-runtime`, closes GitHub Issue [#4](https://github.com/0xFE1C/AXION/issues/4))**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46784436511`](https://github.com/0xFE1C/AXION/actions/runs/46784436511) (`046e8306a439d1ba4ac55c7e1275ff9372bf8752`, **9/9 jobs green on the first attempt across Linux, Windows, and macOS**)

> **Gate rule:** No M7 (`012-ios-runtime` — macOS `xcrun simctl` lifecycle & Xcode detection, remote-Mac SSH bridge, cloud-device MCP adapter, cross-platform framework fallback, closing GitHub Issue [#5](https://github.com/0xFE1C/AXION/issues/5)) production feature work starts until the product owner provides written approval of this G5 M6 report.

---

## 1. What Was Completed

All **5 M6 tasks** (`TASK-011-01`..`05`) covering **8 requirements** (`REQ-011-01`..`08`), **4 NFRs** (`NFR-011-01`..`04`), and **9 acceptance criteria** (`AC-011-01`..`09`) are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json) (**92/134** cumulative ACs passing across M0–M6), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl). GitHub Issue [#4](https://github.com/0xFE1C/AXION/issues/4) (`[R00/R07] Android runtime`) is **CLOSED** (**6 of 8** baseline R00 defects are now closed; remaining open issues are strictly scheduled for future milestones: `#5` M7 iOS, `#2` M10 Codegraph).

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **Feature `011` Plan & Real Per-OS Virtualization Probe** (`TASK-011-01`, `TASK-011-02`) | Authored normative [`011-android-runtime/plan.md`](../features/011-android-runtime/plan.md) aligning `ADR-0012` & `R07`; built `acceleration.rs` replacing baseline hardcoded Windows `Whpx` (closing `#4`) with real Linux `/dev/kvm`, macOS `kern.hv_support`, Windows WHPX/Hyper-V CIM/OptionalFeature probe, and `emulator -accel-check` parser reporting `Supported`, `Fixable`, or `SoftwareOnly` with exact remediation and slow-emulation warnings | `fce003f` | [`f011-android-runtime.log`](evidence/m6/f011-android-runtime.log) | DONE |
| **SDK Runtime Manager, Dual CLI Adapter & Resumable Checksums** (`TASK-011-02`, `TASK-011-03`) | Built `sdk_manager.rs` supporting all 6 SDK components (`cmdline-tools`, `platform-tools`, `build-tools`, `emulator`, `platform`, `system-image`) strictly outside Android Studio (`NFR-011-03`), explicit license acceptance persisted prior to download (`NFR-011-04`), safe-Rust resumable HTTP `Range` (`206`) downloads with `ring` SHA-256 verification (`NFR-011-01`), disk-space guard, `ManualSdkFallback` (`REQ-011-01` §8), clean uninstall, and `AndroidCliDialect` switching seamlessly between modern `android sdk`/`android emulator` and legacy `sdkmanager`/`emulator` | `fce003f` | [`f011-android-runtime.log`](evidence/m6/f011-android-runtime.log) | DONE |
| **AVD Lifecycle, Resource Cap, Unified ADB Device Port & WiFi QR Fallback** (`TASK-011-02`, `TASK-011-03`) | Built `avd.rs` (Phone/Tablet/Foldable presets, host ABI matching + closest-ABI mismatch warning `REQ-011-03` §8, create/start/stop/snapshot save & restore/wipe, disk/RAM warnings + automatic memory cap + explicit override consent `REQ-011-07`); built `device_port.rs` (safe-Rust length-prefixed ADB TCP wire client, `Grpc` -> `Scrcpy` -> `AdbScreenshotPoll` warning fallback, S-04 frame/input forwarding, all 15 agent tools tagged `"untrusted_data": true` with `PermissionPolicy`-gated `shell` & unsupported-capability labeling, Android 11+ CSPRNG `WIFI:T:ADB` QR pairing with log redaction + automatic USB `adb` manual card fallback `REQ-011-08` §8) | `fce003f` | [`f011-android-runtime.log`](evidence/m6/f011-android-runtime.log) | DONE |
| **Frameworks, Managed JDK, Emulator Dock UI & E2E No-Virt Demo** (`TASK-011-04`, `TASK-011-05`) | Built `frameworks.rs` (Flutter, React Native/Expo, and Kotlin/Java Gradle detection, incompatible host JDK override with consented checksummed managed JDK 17/21 `REQ-011-06` §8, build -> install -> launch -> hot reload); enabled `android_emulator` (`available: true`) in `NativeToolRegistry`; upgraded `Tab 5: Emulator` in `ui/WorkbenchView.slint` & `ui/app.slint` with acceleration/transport badges, software/low-RAM warning banner, interactive tap viewport, `WiFi QR` / `Setup`, `Back`/`Home`/`Rotate`/`Hot Reload`/`Shot` controls; verified `TST-011-01`..`09` and visually verified `m6-android-emulator-dock.png` | `fce003f`, `046e830` | [`m6-android-emulator-dock.png`](evidence/m6/m6-android-emulator-dock.png), [`f011-android-runtime.log`](evidence/m6/f011-android-runtime.log) | DONE |
| **M6 Exit Verification & G5 Report** | Fresh debug build (`target/debug/axion-app`, `636M`), full local workspace suite (**138/138 passed**), 3-OS CI confirmation (**9/9 green** on first attempt across Linux, Windows, and macOS), GitHub Issue `#4` verified `CLOSED`, and this G5 Gate Report | *(this commit)* | [`m6-local-demo.log`](evidence/m6/m6-local-demo.log), [`m6-final-ci.json`](evidence/m6/m6-final-ci.json) | DONE |

---

## 2. M6 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green, first attempt)**

Verified on GitHub Actions run [`46784436511`](https://github.com/0xFE1C/AXION/actions/runs/46784436511) (`046e8306a439d1ba4ac55c7e1275ff9372bf8752`, full JSON record in [`m6-final-ci.json`](evidence/m6/m6-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** (`12s`) | [Job `143130653082`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130653082) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** (`7s`) | [Job `143130653121`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130653121) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** (`20s`) | [Job `143130653225`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130653225) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** (`1m19s`) | [Job `143130653224`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130653224) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** (`30s`) | [Job `143130653222`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130653222) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** (`16s`) | [Job `143130652847`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130652847) |
| Test (`linux`) | `ubuntu-latest` | **PASS** (`6m20s`) | [Job `143130653330`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130653330) |
| Test (`windows`) | `windows-latest` | **PASS** (`9m19s`) | [Job `143130653103`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130653103) |
| Test (`macos`) | `macos-latest` | **PASS** (`8m26s`) | [Job `143130653322`](https://github.com/0xFE1C/AXION/actions/runs/46784436511/job/143130653322) |

**Local M6 final fresh verification on `046e830`** ([`m6-local-demo.log`](evidence/m6/m6-local-demo.log), host: Arch Linux x86_64, 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`636M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `image`, `slint`.
- Zero new third-party supply-chain crates added (`ring 0.17`, `tokio 1.54`, `axion-core` were already in `Cargo.lock`).
- `cargo test -j 4 --workspace --no-fail-fast`: **138 passed, 0 failed, 0 ignored** (up from 129 in M5, 120 in M4, 113 in M3, 79 in M2, 64 in M1, 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 allowed transitive `unmaintained` warnings).

### 2.2 M6 Exit Criteria Verification (`milestones.md`) — **PASS**

Exit criterion: *"On a host without virtualization, an app builds, installs, and is tapped by the agent"* (all 9 Feature `011` ACs verified in [`f011-android-runtime.log`](evidence/m6/f011-android-runtime.log) and [`m6-local-demo.log`](evidence/m6/m6-local-demo.log)):

1. **`TST-011-01` (`AC-011-01`, `REQ-011-01`, `NFR-011-01`, `NFR-011-03`, `NFR-011-04`):** Refuses download without explicit license consent; recovers from mid-transfer `platform-tools` truncation via HTTP `Range: bytes=<offset>-` (`206 Partial Content`); verifies `ring` SHA-256 checksums for all 6 SDK components; rejects corrupted digests; exposes `ManualSdkFallback` and dual `AndroidCliDialect` (`android sdk` / legacy `sdkmanager`); cleanly uninstalls with zero leftovers.
2. **`TST-011-02` (`AC-011-02`, `REQ-011-02`, closes Issue `#4`):** Verifies Linux (`Kvm`, `Fixable` permission, `SoftwareOnly`), Windows (`Whpx`, `Fixable` feature, `SoftwareOnly` guest VM — proving Windows no longer hardcodes `Whpx`), macOS (`Hvf`, `SoftwareOnly`), and `emulator -accel-check` output parsing.
3. **`TST-011-03` (`AC-011-03`, `REQ-011-03`):** Creates Phone, Tablet, and Foldable AVDs with host-matched ABI (`x86_64`/`arm64-v8a`), verifies closest-ABI mismatch warning fallback (`REQ-011-03` §8), start + gRPC discovery `.ini`, save/restore snapshot, stop, and wipe.
4. **`TST-011-04` (`AC-011-04`, `REQ-011-04`, `NFR-011-02`, `ADR-0012`):** Verifies `Grpc` -> `Scrcpy` -> `AdbScreenshotPoll` warning fallback chain, streams valid `360x640` RGBA dock frames, and forwards `Tap`, `TextInput`, `KeyPress`, `Rotate`, `Back`, and `Home` within S-04 frame/latency budgets.
5. **`TST-011-05` (`AC-011-05`, `REQ-011-05`):** Executes all 15 required agent tools over ADB wire framing (`install_package`, `launch_app`, `tap`, `swipe`, `type_text`, `press_key`, `screenshot`, `ui_hierarchy_dump`, `filtered_logcat`, `screen_record`, `set_orientation`, `set_locale`, `set_network_conditions`, `grant_permission`, and permission-gated `shell`), verifies `"untrusted_data": true` on every response, rejects unapproved `shell` under `WorkspaceWrite`, and labels unsupported capabilities with closest alternatives (`REQ-011-05` §8).
6. **`TST-011-06` (`AC-011-06`, `REQ-011-06`):** Detects Flutter (`pubspec.yaml`), React Native/Expo (`package.json`), and Kotlin/Java Gradle (`settings.gradle.kts`/`app/build.gradle.kts` including `applicationId` & JDK requirement), overrides incompatible host JDK 23 with consented checksummed managed Temurin JDK 17 (`jdk-decision.json`), and runs build -> install -> launch -> hot reload.
7. **`TST-011-07` (`AC-011-07`, `REQ-011-07`):** Emits low-disk & low-RAM warnings, automatically enforces a safe memory cap (`1536 MiB`), supports explicit user override consent, and blocks launch if the cap cannot be applied without explicit consent (`REQ-011-07` §8).
8. **`TST-011-08` (`AC-011-08`, `REQ-011-08`):** On a non-virtualized host, offers software emulation (with plain speed warning) and physical Android pairing via CSPRNG `WIFI:T:ADB` QR (redacted in logs) + automatic USB `adb` manual instructions card fallback on WiFi failure (`REQ-011-08` §8), driving both software AVD and physical device through the exact same `AndroidDeviceSession` API.
9. **`TST-011-09` (`AC-011-09`, [`m6-android-emulator-dock.png`](evidence/m6/m6-android-emulator-dock.png)):** End-to-end no-KVM/WHPX demo: probes `SoftwareOnly`, starts a 1536 MiB capped software AVD, provisions managed JDK 17 over loopback mirror, builds `com.axion.counter`, installs/launches/hot-reloads over ADB wire framing, verifies `ui_hierarchy_dump` transitions from `Ready` to `Tapped 1` after agent `tap(180, 295)`, and renders the live **Android Emulator & Device Dock** inside `AppWindow` (visually verified clean with zero clipping).

---

## 3. Risks, Unknowns & Blocked Capabilities

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Headless 3-OS CI runners lack nested KVM/WHPX & gigabyte Android system images** | 3-OS CI verifies real OS probe evaluation, real HTTP `Range`/SHA-256 provisioning, and real ADB wire framing against a loopback HTTP SDK mirror + `LoopbackAdbMockServer` (per owner-approved G5 M5 strategy). | Production `axion-runtime-mobile` ships real `/dev/kvm`, `kern.hv_support`, Windows CIM/WHPX probes, real HTTP `Range` downloads, and real TCP ADB framing (`127.0.0.1:5037`) for user hosts; bare-metal Android AVD + physical phone smoke matrix scheduled before M11 beta. | Engineering |
| **Upstream `sdkmanager`/`emulator` deprecation & AEHD sunset (`2026-12-31`)** | Google is migrating from legacy `sdkmanager`/`emulator` to `android sdk`/`android emulator`; HAXM is dropped and AEHD sunsets end of 2026 (`R07`). | Isolated behind `AndroidCliDialect` so switching CLI dialect requires zero caller changes; Windows guidance explicitly prioritizes WHPX and flags AEHD sunset. | Engineering |

```
Blocked: Provisioning multi-GB Android system images and booting a nested KVM/WHPX emulator inside ephemeral 3-OS GitHub Actions CI runners
Tried: Evaluated installing full Android system images (~1.5 GB per OS) and nested hardware virtualization on ubuntu-latest, windows-latest, and macos-latest.
Result: Ephemeral CI VMs do not expose nested Windows WHPX/Linux KVM uniformly and multi-GB downloads per push would break CI reliability and time budgets.
Ships instead: Real per-OS virtualization probes (`acceleration.rs`), real resumable SHA-256 SDK/JDK provisioning (`sdk_manager.rs`, `frameworks.rs`), and real 4-hex-digit TCP ADB wire client (`device_port.rs`), verified deterministically across Linux, Windows, and macOS CI via loopback HTTP SDK mirror + `LoopbackAdbMockServer` + injectable virtualization snapshots (approved at G5 M5).
User loses: Live multi-GB emulator image boot inside CI only; user desktops invoke the exact same provisioning, OS probes, CLI adapter, and ADB wire protocol.
Issue: Tracked in `.specs/features/011-android-runtime/plan.md` (manual bare-metal Android AVD + physical device smoke matrix before M11 beta).
```

```
Blocked: Local `cargo-deny` execution on the Arch Linux developer host
Tried: Local PATH check (`command -v cargo-deny`); Arch system Rust package omits `cargo-deny`.
Result: `cargo deny check` runs in GitHub Actions CI rather than locally.
Ships instead: `cargo-deny` runs on every push/PR in CI and passed cleanly (Job 143130653222 in Run 46784436511).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

---

## 4. Open Questions for the Product Owner

1. **Gate G5 (M6) Sign-off & M7 Authorization:** Do you approve exiting **M6 — Android** and starting **M7 — iOS** ([`012-ios-runtime`](../features/012-ios-runtime/spec.md): macOS Xcode & `xcrun simctl` lifecycle/apps/URLs/location/push/screenshots/video, Simulator Dock view + input injection, Android-parity agent tools, Windows/Linux three working paths — remote Mac over SSH, cloud-device MCP adapter, and cross-platform Android/web fallback — user-initiated Xcode guidance with zero Apple binary redistribution, closing GitHub Issue [#5](https://github.com/0xFE1C/AXION/issues/5))?
   - **Recommended default:** Approve G5 (M6) and authorize M7.
2. **M7 iOS Verification Strategy on CI Runners:** In 3-OS GitHub Actions runners (where Linux/Windows lack Xcode/Apple hardware and `macos-latest` has no remote SSH Mac pair), should M7 implement real async `tokio::process::Command` Xcode/`xcrun simctl` detection & control on macOS, real remote-Mac SSH tunnel/bridge client + explicit cloud-device MCP adapter (replacing the baseline fabricated cloud ID & blocking `std::process` in `ios.rs`, closing `#5`), and verify all 6 ACs (`AC-012-01`..`06`, including Windows remote-Mac boot + tap demo & live Simulator Dock UI) deterministically on all 3 CI OSes via a loopback `axion-ios-bridge` / SSH-tunnel mock server & injectable Xcode/simctl harness?
   - **Recommended default:** Yes — wire real async `xcrun simctl` (macOS), real SSH remote-Mac bridge client, real MCP cloud-device adapter interface (zero Apple binaries bundled, zero GPL-3.0 AXe bundled), and verify deterministically across Linux, Windows, and macOS CI.

---

## 5. Proposed Next Phase

- **Next milestone:** **M7 — iOS** (per [`.specs/plan/milestones.md`](../plan/milestones.md)):
  - **Feature `012-ios-runtime` (`TASK-012-01`..`05`, `AC-012-01`..`06`, closes GitHub Issue [#5](https://github.com/0xFE1C/AXION/issues/5)):**
    - Real async Xcode & CLT detection (`xcode-select -p`, license check) + non-blocking `xcrun simctl` lifecycle (list/boot/shutdown, install/launch, open URL, set location, simulate push, screenshot, video) on macOS (`REQ-012-01`, `REQ-012-05`).
    - Simulator Dock view & input injection with `simctl` + screenshot polling fallback warning (`REQ-012-02`, `REQ-012-02` §8).
    - Android-parity agent tool surface (`tap`, `swipe`, `type`, `screenshot`, `ui_hierarchy`, `logs`) tagged `"untrusted_data": true` + closest `simctl` equivalent labeling (`REQ-012-03`, `NFR-012-04`).
    - Windows/Linux three working non-dead-end paths: remote Mac over SSH (measuring & bounding latency per S-05 / `NFR-012-01`), cloud device service via MCP (replacing baseline fabricated adapter ID), and cross-platform Android/web path (`REQ-012-04`, `AC-012-04`, `AC-012-06`).
    - Enable `ios_simulator` (`available: true`) in `NativeToolRegistry`.
