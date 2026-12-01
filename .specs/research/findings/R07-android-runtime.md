# R07 - Android Runtime

Status: **In progress** - provisioning, acceleration, and device-control paths verified; two primary
CLIs are now officially deprecated, and several local gaps were found.
Access date for all sources: 2026-12-01.

## 1. Questions

Can AXION provision the Android toolchain without Android Studio, run AVDs on accelerated and
non-accelerated hosts, drive emulators and physical devices with one tool surface, and integrate
Flutter/React Native/Gradle projects?

## 2. Evidence

- **Deprecation (critical):** `developer.android.com/tools/sdkmanager` states "The `sdkmanager` tool is
  deprecated. Instead, use the Android CLI `android sdk` command" (`android sdk install/list/update/remove`).
  `developer.android.com/studio/run/emulator-commandline` states "The `emulator` tool is deprecated" and
  points to `android emulator create/start/stop/list`. Legacy flags remain documented
  (`--licenses`, `--sdk_root`, `--package_file`, `--uninstall`, `-avd`, `-no-window`, `-gpu`, `-accel`,
  `-accel-check`, `-grpc-use-token`, `-idle-grpc-timeout`).
- **Acceleration:** KVM on Linux; WHPX on Windows (Win10 1803+); Hypervisor.framework on macOS (10.10+).
  `emulator -accel-check` is the sanctioned probe. **AEHD is sunset 2026-12-31**; HAXM is dropped since
  emulator 36.2.x. Windows VM acceleration cannot run inside another VM (blocks container CI).
- **Device control:** `adb pair ipaddr:port` (Android 11+, pairing code or QR), `adb connect`; ADB Wi-Fi
  2.0 on Android 17 + adb 37.0.0 with mDNS auto-reconnect. Stills/recording via `adb exec-out screencap`
  and `shell screenrecord`; hierarchy via `uiautomator dump`; logs via `logcat`.
- **Local code check:** `android.rs::detect_host_hypervisor` returns `Whpx` for Windows **unconditionally**
  (no probe), so every Windows host reports accelerated. There is no sdkmanager/avdmanager invocation,
  no license acceptance, no checksum verification, no QR pairing, and no JDK/Flutter/RN/Gradle detection.

## 3. Versions and licenses (verify at clone/install time)

| Component | Version | License | Confidence |
| --- | --- | --- | --- |
| scrcpy | 5.0.1 | Apache-2.0 | repository LICENSE |
| Maestro | 2.13.0 | Apache-2.0 | repository LICENSE |
| Appium | 4.0.2 | Apache-2.0 | repository LICENSE |
| Android SDK / emulator / cmdline-tools | latest channel | Android SDK License (not OSS) | acceptance via license flow; redistribution **verify** |

## 4. Recommendation

- **Primary: Android SDK CLI + emulator gRPC.** Use `sdkmanager`/`avdmanager` now, but behind an adapter
  so switching to `android sdk` / `android emulator` is a single implementation swap before the
  deprecation removes the legacy CLIs. Frame path: emulator gRPC with `-grpc-use-token` and the token/port
  from the AVD discovery ini (already parsed locally). Stills/recording/hierarchy/logs via adb.
- **Fallback: scrcpy** (Apache-2.0) for frames and input over adb, independent of SDK coupling; and a
  physical device over USB/WiFi with QR pairing using the same agent tools.
- **Reject as runtime dependencies:** Maestro and Appium are test frameworks at the wrong layer; keep
  them as optional test adapters after M6.
- **Fix now (planning):** real Windows hypervisor probe; license acceptance, checksums, JDK management,
  and Flutter/RN/Expo/Gradle detection.

## 5. Local baseline gaps

| Gap | Evidence |
| --- | --- |
| Windows acceleration always reported | `crates/axion-runtime-mobile/src/android.rs` |
| No provisioning/license/checksum flow | no sdkmanager/avdmanager calls |
| No QR/WiFi pairing | no `adb pair` integration |
| No framework/JDK detection | no Flutter/RN/Gradle detection |
| Deprecated CLIs assumed | code/docs do not mention `android sdk` / `android emulator` |

## 6. Risks and open questions

- **Deprecation clock:** the documented commands are deprecated today; AEHD support ends 2026-12-31.
  The adapter must be ready to switch before the legacy commands disappear.
- **Unverified:** emulator gRPC `.proto` location and the `pid_<pid>.ini` `grpc.port`/`grpc.token` keys
  (AOSP path returned 404); sdkmanager checksum-enforcement wording; the exact JDK matrix.
- **Policy:** SDK packages are license-gated and not open source. Provision on the user's machine after
  explicit consent; never bundle.
- Hosts without virtualization must still reach a running app through software emulation or a physical
  device (feature 011 AC).
- Reference hardware (open decision #7) is required for frame-path budgets.

## 7. References

- Android `sdkmanager` (deprecation), https://developer.android.com/tools/sdkmanager, accessed 2026-12-01.
- Android emulator command line (deprecation), https://developer.android.com/studio/run/emulator-commandline.
- Emulator acceleration, https://developer.android.com/studio/run/emulator-acceleration.
- adb, https://developer.android.com/tools/adb.
- scrcpy, https://github.com/Genymobile/scrcpy.
- Maestro, https://github.com/mobile-dev-inc/Maestro; Appium, https://github.com/appium/appium.
- Local: `crates/axion-runtime-mobile/src/android.rs`, `tests/android_avd.rs`.

## 8. Acceptance bar

Complete when the CLI adapter strategy, license/checksum flow, hypervisor probe, and QR pairing are
specified for S-04/S-12 and the gRPC discovery keys are verified. Until then this finding stays
**In progress**; no device claim is made.
