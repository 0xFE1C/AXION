# Plan - Feature 011 - Android runtime (no Android Studio)

Status: **Authoritative (M6 — approved at G5 M5, 2026-12-02)** · Milestone: M6
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADR: [ADR-0012](../../decisions/ADR-0012-android-control-path.md) · Research: [R07](../../research/findings/R07-android-runtime.md) · Issue: [#4](https://github.com/0xFE1C/AXION/issues/4)

## 1. Summary and approach

`axion-runtime-mobile` delivers a standalone, zero-Android-Studio Android runtime under `~/.axion/toolchains/android/` (`NFR-011-03`) with five cohesive subsystems:

1. **SDK & JDK Runtime Manager (`sdk_manager.rs`, `REQ-011-01`, `NFR-011-01`, `NFR-011-04`):** Consented, license-recorded, resumable HTTP `Range` downloads verified with `ring` SHA-256 checksums for all 6 SDK components (`cmdline-tools`, `platform-tools`, `build-tools`, `emulator`, `platform`, `system-image`) plus clean uninstall, behind an `AndroidCliDialect` adapter supporting both modern `android sdk` / `android emulator` and legacy `sdkmanager` / `avdmanager` / `emulator` (`ADR-0012`, `R07`).
2. **Per-OS Hardware Virtualization Probe (`acceleration.rs`, `REQ-011-02`, closes Issue [#4](https://github.com/0xFE1C/AXION/issues/4)):** Probes real Linux `/dev/kvm` R/W access, macOS `sysctl -n kern.hv_support`, and Windows WHPX/Hyper-V state (removing the baseline hardcoded Windows `Whpx` defect), returning `Supported`, `Fixable` (with exact remediation commands), or `SoftwareOnly` (with explicit slow-emulation warning and physical-device pairing guidance).
3. **AVD Preset Lifecycle & Resource Cap (`avd.rs`, `REQ-011-03`, `REQ-011-07`):** Creates phone/tablet/foldable AVDs with host-matched ABI (or closest available ABI with explicit mismatch warning), supports create/start/stop/snapshot/wipe, checks host disk and RAM before boot, warns when resources are tight, and enforces a safe emulator memory cap unless the user grants explicit override consent.
4. **Unified Device Port, Emulator Dock Stream & 15 Agent Tools (`device_port.rs`, `REQ-011-04`, `REQ-011-05`, `REQ-011-08`, `NFR-011-02`):** Drives accelerated AVDs, software AVDs, physical USB devices, and Android 11+ WiFi QR-paired physical devices through one `AndroidDeviceSession` API over safe-Rust TCP ADB wire framing (`host:transport:<serial>`), with emulator gRPC primary frame path -> `scrcpy` fallback -> `adb` screenshot polling fallback with visible warning, full touch/keyboard/rotation/back/home input forwarding, all 15 agent tools tagged `"untrusted_data": true`, and permission-gated shell execution.
5. **Framework & Managed JDK Integration (`frameworks.rs`, `REQ-011-06`):** Detects Flutter, React Native/Expo, and Kotlin/Java (Gradle) projects, provisions compatible consented JDKs (17/21 LTS) when host JDK is absent or incompatible, and runs build -> install -> launch -> hot reload against any connected device session.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Zero Android Studio required; same tool surface for accelerated AVD, software AVD, and physical USB/WiFi devices; no dead ends. |
| II Architecture | PASS | Ports-and-adapters behind `AndroidCliDialect`, `AccelerationProbe`, `AdbTransport`, and `FrameStreamTransport`; `axion-core` stays pure (`serde` + `thiserror`); UI stays off blocking I/O. |
| III Security | PASS | `unsafe_code = "deny"`; all device screenshots/UI XML/logcat/shell results tagged `"untrusted_data": true`; `shell` and mutating tools checked through `PermissionPolicy`; WiFi QR pairing password generated via CSPRNG (`ring`) and redacted from logs; SDK never bundled (explicit license consent recorded before download). |
| IV Connectivity | PASS | No provider account/cookie capture (`ADR-0026` unaffected); loopback ADB & SDK downloads respect local/sandbox rules. |
| V Quality | PASS | Every AC (`AC-011-01`..`09`) mapped 1:1 to automated tests (`TST-011-01`..`09`) verified across Linux, Windows, and macOS CI. |
| VI Supply chain | PASS | Zero new third-party crates added to `Cargo.lock` (reuses workspace `ring`, `tokio`, `axion-core`, `axion-storage`, `serde`, `thiserror`, `tracing`). |
| VII UX | PASS | Emulator Dock displays acceleration mode, frame transport, low-RAM/software warnings, interactive tap viewport, hardware buttons (`Back`, `Home`, `Rotate`), `Hot Reload`, `Setup Runtime`, and `Pair WiFi QR`. |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> evidence ledger (`TASK-011-01`..`05`) with Gate G5 (M6) owner sign-off before M7. |

## 3. Architecture and components

- `crates/axion-runtime-mobile/src/acceleration.rs`: `AccelerationStatus`, `HostProbeSnapshot`, `probe_host_acceleration`, `evaluate_host_probe`, `parse_accel_check_output`.
- `crates/axion-runtime-mobile/src/sdk_manager.rs`: `AndroidCliDialect`, `AndroidSdkComponent`, `SdkComponentSpec`, `SdkConsentRecord`, `SdkProvisionReceipt`, `ManualSdkFallback`, `SdkRuntimeManager` (resumable HTTP `Range` download + `ring` SHA-256 verification + license persistence + clean uninstall).
- `crates/axion-runtime-mobile/src/avd.rs`: `AvdPreset`, `HostArch`, `HostResources`, `ResourcePreflight`, `AvdDefinition`, `AvdSnapshot`, `AvdManager` (create, start, stop, snapshot save/load, wipe, ABI matching, RAM/disk warnings and memory cap enforcement).
- `crates/axion-runtime-mobile/src/device_port.rs`: `AndroidStreamTransport` (`Grpc`, `Scrcpy`, `AdbScreenshotPoll`), `DeviceConnectionKind` (`AcceleratedAvd`, `SoftwareAvd`, `PhysicalUsb`, `PhysicalWifi`), `WifiQrPairingPayload`, `UsbManualInstructionsCard`, `AdbWireClient` (safe-Rust length-prefixed ADB protocol over TCP), `LoopbackAdbMockServer` (deterministic 3-OS CI server), `AndroidDeviceSession` (frames, input forwarding, all 15 agent tools with `PermissionPolicy` gating and `"untrusted_data": true`).
- `crates/axion-runtime-mobile/src/frameworks.rs`: `AndroidFramework` (`Flutter`, `ReactNativeExpo`, `GradleKotlinJava`), `JdkSpec`, `JdkSelectionDecision`, `JdkManager`, `FrameworkProject`, `FrameworkRunOutcome`, `detect_android_framework`, `FrameworkRunner`.
- `crates/axion-runtime-mobile/src/android.rs`: retains existing types/functions for backwards compatibility while delegating `detect_host_hypervisor()` to the real per-OS `acceleration::probe_host_acceleration()` probe (fixing Issue [#4](https://github.com/0xFE1C/AXION/issues/4)).
- `crates/axion-services/src/tools.rs`: marks `android_emulator` tool `available: true` in `NativeToolRegistry`.
- `ui/WorkbenchView.slint` & `ui/app.slint`: live Emulator Dock UI with acceleration/transport badges, warning banner, interactive viewport, hardware keys, hot reload, and WiFi QR pairing action.

## 4. Data model and storage

- Managed SDK/JDK receipts live under `<toolchain_root>/receipts/` (`sdk-receipt.json`, `jdk-receipt.json`) and `<toolchain_root>/licenses/axion-license-acceptance.json`.
- AVD configs and snapshots live under `<toolchain_root>/avds/<avd_name>.avd/` and are indexed in `AxionStore` (`TABLE_RUNTIME_DEVICES`, `RuntimeDeviceKind::AndroidAvd` / physical device records) with zero secrets stored in `redb`.

## 5. Contracts

- **ADB Wire Protocol:** Standard 4-hex-digit length-prefixed TCP framing (`<len4><payload>`) -> `OKAY` / `FAIL<len4><msg>` over loopback ADB server (`127.0.0.1:5037` default, configurable for CI).
- **Android CLI Adapter (`AndroidCliDialect`):** Prefers `android sdk` / `android emulator` when installed, transparently falls back to `sdkmanager` / `avdmanager` / `emulator`.
- **Untrusted Data Contract:** Every tool JSON payload returned by `AndroidDeviceSession` sets `"untrusted_data": true` and includes `"device_kind"` and `"transport"`.

## 6. Key decisions (ADR links)

- [ADR-0001 license](../../decisions/ADR-0001-license.md) (Apache-2.0; Android SDK never bundled, provisioned with explicit user license acceptance).
- [ADR-0002 crate layout](../../decisions/ADR-0002-crate-layout.md) (`axion-runtime-mobile` adapter crate; `axion-core` and `axion-ui` boundaries untouched).
- [ADR-0012 Android control path](../../decisions/ADR-0012-android-control-path.md) (CLI adapter + emulator gRPC primary + scrcpy fallback + ADB screenshot polling fallback + physical USB/WiFi QR parity).

## 7. Test strategy

Per owner-approved G5 M5 verification strategy, production code ships real per-OS virtualization probes, real resumable HTTP/SHA-256 provisioning, and real ADB wire framing; 3-OS CI verifies all 9 ACs deterministically via a loopback HTTP SDK/JDK mirror, injectable host virtualization snapshots, and `LoopbackAdbMockServer`:

- `TST-011-01` (`AC-011-01`): `crates/axion-runtime-mobile/tests/android_runtime_acceptance.rs` — consent rejection without license, resumable `Range` download from truncated `.part`, SHA-256 verification + corruption rejection, manual SDK fallback on failure, clean uninstall.
- `TST-011-02` (`AC-011-02`): real Linux/macOS/Windows probe matrix reporting `Supported`, `Fixable`, and `SoftwareOnly` with exact reasons and remediation (verifies Windows no longer hardcodes `Whpx`).
- `TST-011-03` (`AC-011-03`): phone/tablet/foldable AVD presets, host ABI matching, closest-ABI mismatch warning fallback, start/stop/snapshot save & restore/wipe.
- `TST-011-04` (`AC-011-04`): emulator frame stream (`Grpc` -> `Scrcpy` -> `AdbScreenshotPoll` warning fallback), S-04 frame/input budget, touch/keyboard/rotation/back/home forwarding.
- `TST-011-05` (`AC-011-05`): all 15 agent tools executed over ADB wire protocol with `"untrusted_data": true`, permission-gated `shell`, and unsupported-capability fallback labeling.
- `TST-011-06` (`AC-011-06`): Flutter, React Native/Expo, and Gradle project detection, incompatible host JDK override with consented managed JDK 17, build -> install -> launch -> hot reload.
- `TST-011-07` (`AC-011-07`): low-RAM/disk warning, automatic emulator memory cap enforcement, and explicit user override consent path.
- `TST-011-08` (`AC-011-08`): no-virtualization host offers software emulation (with speed warning) and physical WiFi QR (`WIFI:T:ADB;...`) + USB fallback (`REQ-011-08` §8), driving both with the exact same agent tool API.
- `TST-011-09` (`AC-011-09`): `crates/axion-app/tests/android_runtime_e2e_ui.rs` — end-to-end no-KVM/WHPX demo: builds an app with managed JDK, installs and launches on software/physical device, agent taps a button and reads updated UI hierarchy, renders live Emulator Dock inside `AppWindow` (`m6-android-emulator-dock.png`).

## 8. Fallback implementations and degradation behavior

Every `REQ-011-01`..`08` §8 blocked path is implemented explicitly:
- `REQ-011-01`: interrupted download resumes from `.part` via HTTP `Range` and surfaces `ManualSdkFallback` path selection on failure.
- `REQ-011-02`: unavailable virtualization offers software emulation (`-accel off -gpu swiftshader_indirect`) with plain speed warning + physical USB/WiFi QR pairing.
- `REQ-011-03`: unavailable requested ABI image selects closest supported ABI with explicit warning.
- `REQ-011-04`: gRPC stream failure falls back to `scrcpy`, then to `adb` screenshot polling with visible UI warning.
- `REQ-011-05`: unsupported device capability returns closest alternative tool and labeled gap.
- `REQ-011-06`: incompatible host JDK switches to project-supported managed JDK with documented decision record.
- `REQ-011-07`: unapplicable memory cap warns and requires explicit user consent before starting.
- `REQ-011-08`: WiFi QR pairing failure falls back to USB `adb` with structured manual instructions card.

## 9. Security and threat notes

- Untrusted emulator screenshots, `uiautomator` XML, `logcat`, and `shell` output are tagged `"untrusted_data": true` and never escalated to user authority.
- `AndroidDeviceSession::shell` enforces `PermissionPolicy` before invoking ADB shell; arbitrary shell commands require approval or `FullAccessAutonomous`.
- WiFi pairing passwords are generated via `ring::rand::SystemRandom` and never logged in plaintext.
- Android SDK archives are verified via SHA-256 before extraction and never bundled inside AXION distributions.

## 10. Rollout, migration, rollback

- Stored device entries use existing `TABLE_RUNTIME_DEVICES` (`schema v1`, zero schema migration needed).
- Clean uninstall removes `<toolchain_root>` cleanly without touching user projects or system Android Studio installs.

## 11. Risks and mitigations

- **Legacy CLI deprecation (`sdkmanager`/`emulator`):** isolated behind `AndroidCliDialect` so switching to `android sdk` / `android emulator` requires zero caller changes.
- **No nested virtualization on CI VMs:** verified deterministically via injectable host probe snapshots, loopback HTTP mirror, and `LoopbackAdbMockServer`; real hardware smoke matrix runs before M11 beta.

## 12. Research references

- [R07 Android runtime](../../research/findings/R07-android-runtime.md) · [ADR-0012](../../decisions/ADR-0012-android-control-path.md) · GitHub Issue [#4](https://github.com/0xFE1C/AXION/issues/4).
