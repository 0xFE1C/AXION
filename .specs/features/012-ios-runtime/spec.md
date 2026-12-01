# Feature 012 - iOS runtime

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M7 · Depends on: 007, 008, 009 · Personas: P1, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

On macOS with Xcode, AXION controls simulators through simctl. On Windows and Linux it ships remote-Mac, cloud-device, and cross-platform paths instead of declaring iOS unsupported.

## 2. Goals and non-goals

### Goals

- simctl lifecycle, install, launch, screenshots, video, location, push.
- Simulator view with input injection.
- Android-parity agent tools.
- Remote Mac, cloud device, and cross-platform fallbacks.

### Non-goals

- Native iOS emulation on non-Apple hardware.
- Redistributing Apple software.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: simctl lifecycle, install, launch, screenshots, video, location, push.
- As a constrained-environment user (P6), I want the following outcome: simulator view with input injection.
- As a solo full-stack or mobile developer (P1), I want the following outcome: android-parity agent tools.
- As a constrained-environment user (P6), I want the following outcome: remote Mac, cloud device, and cross-platform fallbacks.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-012-01 | On macOS with Xcode, the system shall detect Xcode and command-line tools, list/boot/shut down simulators via xcrun simctl, install and launch apps, open URLs, set location, simulate push, and capture screenshots and video. | MUST | seed §4.4 |
| REQ-012-02 | The simulator view shall display in the dock with input through a mechanism chosen by ADR after R8. | MUST | seed §4.4 |
| REQ-012-03 | Agent tools shall mirror Android: tap, swipe, type, screenshot, UI hierarchy, logs. | MUST | seed §4.4 |
| REQ-012-04 | On Windows and Linux, the system shall offer three working paths: remote Mac over SSH with the same tools, cloud device service through MCP, and a cross-platform framework tested on Android and web; none may be presented as merely unsupported. | MUST | seed §4.4 |
| REQ-012-05 | Installing Xcode shall be user-initiated; AXION guides the user but never redistributes Apple software. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-012-01 | Given macOS with Xcode, when each listed operation runs, then it succeeds and reports the simulator state. | REQ-012-01 | simctl + remote-Mac demo |
| AC-012-02 | Given a booted simulator, when displayed, then the view renders and input works through the chosen mechanism. | REQ-012-02 | simctl + remote-Mac demo |
| AC-012-03 | Given a simulator, when the agent invokes each tool, then it succeeds or names the closest simctl equivalent. | REQ-012-03 | simctl + remote-Mac demo |
| AC-012-04 | Given Windows or Linux, when iOS work is requested, then all three paths are offered with setup guidance and at least one does not require local Apple hardware. | REQ-012-04 | simctl + remote-Mac demo |
| AC-012-05 | Given missing Xcode, when guided, then installation is performed by the user and AXION ships no Apple binaries. | REQ-012-05 | simctl + remote-Mac demo |
| AC-012-06 | Given Windows, when a remote-Mac session runs, then it boots a simulator and performs a tap. | REQ-012-04, REQ-012-03 | remote-Mac end-to-end |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-012-01 | Remote latency is shown and bounded by an S-05 budget. | Measured per test strategy and the feature plan |
| NFR-012-02 | No Apple software is redistributed. | Measured per test strategy and the feature plan |
| NFR-012-03 | Simulator state is reported accurately. | Measured per test strategy and the feature plan |
| NFR-012-04 | All paths use the same agent tool surface. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Xcode license not accepted.
- Simulator fails to boot.
- Remote connection drops.
- Cloud quota exhausted.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-012-01 | If Xcode is absent, guide installation and offer remote-Mac or cloud-device paths. |
| REQ-012-02 | If input injection fails, use simctl commands and screenshot polling with a warning. |
| REQ-012-03 | If a tool is unavailable, expose the closest command and label the gap. |
| REQ-012-04 | If SSH and cloud are unavailable, guide setup and keep the cross-platform Android/web path. |
| REQ-012-05 | If the user cannot install Xcode, use a cloud Mac service. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Native iOS emulation on Windows/Linux.
- App Store publishing automation.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).
- AXe is GPL-3.0 and is never bundled; idb and XcodeBuildMCP are optional and must be verified (R08).

## 12. Open questions

- Resolved at G2 (2026-12-01): remote Mac over SSH in v1; cloud device MCP after M7.
- [NEEDS CLARIFICATION: ADR-0013.]

---
Traceability: REQ-012-01, REQ-012-02, REQ-012-03, REQ-012-04, REQ-012-05 -> AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
