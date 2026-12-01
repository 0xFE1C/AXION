# Feature 011 - Android runtime (no Android Studio)

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M6 · Depends on: 007, 008, 009 · Personas: P1, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

AXION provisions the Android toolchain, runs AVDs, and drives both emulators and physical devices through the same tools, including hosts without hardware virtualization.

## 2. Goals and non-goals

### Goals

- Resumable, checksummed, consented SDK provisioning.
- Acceleration detection with software and physical fallbacks.
- Emulator view with full input and agent tools.
- Framework integration for Flutter, React Native/Expo, and Gradle.

### Non-goals

- Replacing Android Studio for full app authoring.
- iOS development on non-Mac.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: resumable, checksummed, consented SDK provisioning.
- As a constrained-environment user (P6), I want the following outcome: acceleration detection with software and physical fallbacks.
- As a solo full-stack or mobile developer (P1), I want the following outcome: emulator view with full input and agent tools.
- As a constrained-environment user (P6), I want the following outcome: framework integration for Flutter, React Native/Expo, and Gradle.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-011-01 | A Runtime Manager shall provision command-line tools, platform-tools, build-tools, emulator, platform, and system image into an AXION-managed directory, with resumable downloads, checksum verification, explicit license acceptance, and clean uninstall. | MUST | seed §4.4 |
| REQ-011-02 | The system shall check hardware acceleration per OS (KVM, WHPX/Hyper-V, Hypervisor.framework), guide fixes, and say plainly when only slow software emulation is possible. | MUST | seed §4.4 |
| REQ-011-03 | AVD management shall create from presets (phone, tablet, foldable; API level; host-matched ABI), start, stop, snapshot, and wipe. | MUST | seed §4.4 |
| REQ-011-04 | The emulator screen shall display inside the dock with input forwarding (touch, keyboard, rotation, back, home); the frame and input path is decided by ADR after spike S-04. | MUST | seed §4.4 |
| REQ-011-05 | Agent tools shall include install package, launch app, tap, swipe, type, key, screenshot, UI hierarchy dump, filtered logcat, screen recording, orientation, locale, network conditions, permission grants, and permission-gated shell. | MUST | seed §4.4 |
| REQ-011-06 | Framework integration shall detect Flutter, React Native/Expo, Kotlin/Java (Gradle), build, install, launch, hot reload, and manage the required JDK through consented downloads. | MUST | seed §4.4 |
| REQ-011-07 | The system shall warn about disk and memory cost before starting and shall cap emulator memory. | MUST | seed §4.4 |
| REQ-011-08 | When virtualization is unavailable, the system shall offer software emulation with a speed warning and a physical device over adb or WiFi with QR pairing, and shall drive both with the same tools. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-011-01 | Given consent, when provisioning runs, then each component installs under the managed directory with resume, checksum, license record, and uninstall. | REQ-011-01 | AVD + physical-device matrix |
| AC-011-02 | Given a host, when starting the runtime, then acceleration detection reports supported, fixable, or software-only with the exact reason. | REQ-011-02 | AVD + physical-device matrix |
| AC-011-03 | Given presets, when the user creates or controls an AVD, then all listed operations work and the ABI matches the host or the closest supported ABI is stated. | REQ-011-03 | AVD + physical-device matrix |
| AC-011-04 | Given a booted AVD, when displayed, then touch, keyboard, rotation, back, and home input work through the chosen path. | REQ-011-04 | AVD + physical-device matrix |
| AC-011-05 | Given a device, when the agent invokes each listed tool, then it succeeds or reports the specific unsupported capability with the closest alternative. | REQ-011-05 | AVD + physical-device matrix |
| AC-011-06 | Given a supported project, when the user runs it, then build, install, launch, and hot reload work with a managed compatible JDK. | REQ-011-06 | AVD + physical-device matrix |
| AC-011-07 | Given a start request, when resources are low, then a warning is shown and the emulator memory cap is applied or the user explicitly overrides it. | REQ-011-07 | AVD + physical-device matrix |
| AC-011-08 | Given no virtualization, when a device session starts, then software emulation and physical-device pairing are offered and both use the same agent tools. | REQ-011-08 | AVD + physical-device matrix |
| AC-011-09 | Given a host without KVM or WHPX, when a device session runs, then an app builds, installs, launches, and is tapped by the agent. | REQ-011-02, REQ-011-08, REQ-011-05 | no-virtualization end-to-end |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-011-01 | Provisioning is resumable and checksum-verified. | Measured per test strategy and the feature plan |
| NFR-011-02 | The emulator frame path meets the S-04 budget. | Measured per test strategy and the feature plan |
| NFR-011-03 | No Android Studio is required. | Measured per test strategy and the feature plan |
| NFR-011-04 | License acceptance is recorded before download. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- License not accepted.
- Emulator crash.
- Device offline.
- arm64 host with x86 image.
- Disk full during download.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-011-01 | If a download fails, resume and offer a manual SDK path instead of a dead end. |
| REQ-011-02 | If virtualization is unavailable, offer software emulation with a speed warning and a physical device over adb/WiFi. |
| REQ-011-03 | If the requested image is unavailable, use the closest ABI and warn about the difference. |
| REQ-011-04 | If frame streaming fails, fall back to adb screenshot polling with a visible warning. |
| REQ-011-05 | If a tool is unsupported on the device, expose the closest tool and label the gap. |
| REQ-011-06 | If the JDK is incompatible, use the project-supported JDK and document the choice. |
| REQ-011-07 | If the cap cannot be applied, warn and require explicit consent to proceed. |
| REQ-011-08 | If WiFi pairing fails, use USB adb and provide a manual instructions card. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- iOS on Windows/Linux native.
- Play Store publishing automation.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- Android SDK components are license-gated and provisioned on the user's machine, never bundled. Provider-CLI bundling (decision #15) is unrelated.
- [NEEDS CLARIFICATION: sdkmanager/emulator are deprecated; the plan must adopt the android sdk/android emulator adapter at G3 (R07).]
- [NEEDS CLARIFICATION: Reference hardware (decision #7).]
- [NEEDS CLARIFICATION: ADR-0012.]

---
Traceability: REQ-011-01, REQ-011-02, REQ-011-03, REQ-011-04, REQ-011-05, REQ-011-06, REQ-011-07, REQ-011-08 -> AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
