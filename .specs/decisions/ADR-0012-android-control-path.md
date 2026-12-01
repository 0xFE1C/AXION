# ADR-0012 — Android Control Path

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Android tooling is being renamed (sdkmanager/emulator deprecated), acceleration varies by host, and physical devices must share the same tool surface.

## Options considered

- A: require Android Studio (rejected: violates the no-Studio promise).
- B: SDK CLI adapter + emulator gRPC primary + scrcpy fallback (adopted).
- C: adb screenshots only (rejected: too slow for agent control).

## Decision

Adopt B. Provision cmdline-tools/platform-tools/build-tools/emulator/platform/system images into an AXION directory with resumable downloads, checksums, explicit license acceptance, and uninstall. Use sdkmanager/avdmanager now behind a CLI adapter that can switch to `android sdk`/`android emulator`. Frames use emulator gRPC with token/port from the AVD discovery ini; scrcpy is the fallback; stills/recording via adb. Probe KVM/WHPX/Hypervisor.framework; offer software emulation with a warning; physical devices over USB/WiFi with QR pairing use the same tools. Manage the JDK and detect Flutter/RN/Expo/Gradle.

## Fallback if the decision fails

If virtualization is unavailable, software emulation + physical device; if gRPC fails, scrcpy; if WiFi pairing fails, USB adb.

## Consequences

Positive: no Android Studio, one tool surface. Negative: deprecation migration and large downloads. Follow-ups: S-04/S-12; fix the Windows hypervisor probe.

## References

- R07 (Android)
- REQ-011-01..08
- ADR-0011

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
