# Plan - Feature 012 - iOS runtime

Status: **Authoritative (M7 — approved at G5 M6, 2026-12-02)** · Milestone: M7
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADR: [ADR-0013](../../decisions/ADR-0013-ios-control-path.md) · Research: [R08](../../research/findings/R08-ios-runtime.md) · Issue: [#5](https://github.com/0xFE1C/AXION/issues/5)

## 1. Summary and approach

`axion-runtime-mobile` delivers an honest, legal, cross-platform iOS runtime with zero Apple software redistribution (`NFR-012-02`), zero GPL-3.0 `AXe` bundling (`ADR-0013`), zero blocking `std::process::Command` calls, and zero fabricated cloud session IDs (closing GitHub Issue [#5](https://github.com/0xFE1C/AXION/issues/5)):

1. **Async Xcode & `xcrun simctl` Controller (`ios_runtime.rs`, `REQ-012-01`, `REQ-012-05`):** Uses non-blocking `tokio::process::Command` with explicit timeouts to detect Xcode (`xcode-select -p`, `xcodebuild -version`, license status) and verify both `idb` CLI and `idb_companion` (fixing baseline R08 false-positive detection). Exposes full `simctl` lifecycle (`list`, `boot`, `shutdown`, `install`, `launch`, `openurl`, `location`, `push`, `io screenshot`, `io recordVideo`) on macOS, and returns user-initiated `XcodeInstallGuidance` (`ships_apple_binaries: false`) whenever Xcode is missing or its license is unaccepted.
2. **Simulator Dock View & Input Transport (`ios_runtime.rs`, `REQ-012-02`, `REQ-012-02` §8):** Supports `IdbCompanion` primary input/frame transport and automatic `SimctlScreenshotFallback` (with explicit visible warning) when `idb_companion` or direct input injection fails, rendering live simulator RGBA frames inside `ui/WorkbenchView.slint`'s Emulator & Simulator Dock.
3. **Android-Parity Agent Tools (`ios_runtime.rs`, `REQ-012-03`, `NFR-012-04`):** Mirrors Android agent tools (`tap`, `swipe`, `type_text`, `screenshot`, `ui_hierarchy`, `logs`) behind a single `IosDeviceSession` API shared by local macOS `simctl`, remote-Mac SSH bridge, and cloud-device MCP; tags every response `"untrusted_data": true`; gates side effects via `axion-core::permissions::PermissionPolicy`; and returns `ClosestSimctlEquivalent` whenever a tool is unavailable on the active backend (`REQ-012-03` §8).
4. **Three Shipped Windows & Linux Paths (`ios_bridge.rs`, `REQ-012-04`, `NFR-012-01`):** Never declares iOS merely "unsupported" on Windows/Linux. Always surfaces all three working paths with actionable setup steps:
   - **Remote Mac over SSH (`RemoteMacSsh`):** Real safe-Rust newline-delimited JSON-RPC TCP client (`RemoteMacBridgeClient`) over SSH local port-forward tunnel (`ssh -N -L ...`), measuring and bounding RTT latency against the S-05 budget (`NFR-012-01`), with an in-process `LoopbackRemoteMacBridgeServer` for deterministic 3-OS CI verification (`AC-012-06`).
   - **Cloud Device Service via MCP (`CloudDeviceMcp`):** Real JSON-RPC `tools/call` MCP client (`McpCloudIosClient`, e.g., `XcodeBuildMCP` MIT or authorized cloud device MCP) that genuinely calls the configured endpoint and fails cleanly with quota/setup diagnostics when unreachable — completely removing the baseline fabricated `cloud-ios:expo:*` stub (closing Issue [#5](https://github.com/0xFE1C/AXION/issues/5)).
   - **Cross-Platform Framework Path (`CrossPlatformAndroidWeb`):** Guides and runs the shared Flutter/React Native/Web app on AXION's M6 Android Runtime and M5 Browser Dock with zero local Apple hardware required (`AC-012-04`, `REQ-012-04` §8).

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | macOS native `simctl` + three honest shipped non-macOS paths (remote Mac SSH, cloud MCP, cross-platform Android/web); zero dead ends. |
| II Architecture | PASS | Ports-and-adapters (`IosTransport` trait implemented by `LocalSimctlTransport`, `RemoteMacBridgeClient`, `McpCloudIosClient`, and deterministic `MockSimctlTransport`); async `tokio::process::Command` with bounded timeouts; `axion-core` & `axion-ui` boundaries preserved. |
| III Security | PASS | `unsafe_code = "deny"`; `"untrusted_data": true` on all simulator/bridge/MCP tool outputs; `PermissionPolicy` checked before mutations; SSH/bridge credentials stored solely as opaque OS keychain `secret_ref` handles; zero Apple binaries or GPL-3.0 `AXe` bundled. |
| IV Connectivity | PASS | No provider account/cookie capture (`ADR-0026` unaffected); SSH/MCP connections use explicit user-configured endpoints. |
| V Quality | PASS | 1:1 AC-to-test mapping (`TST-012-01`..`06`) verified across Linux, Windows, and macOS CI. |
| VI Supply chain | PASS | Zero new third-party crates added to `Cargo.lock`; `AXe` (GPL-3.0) never bundled or linked (`ADR-0013`). |
| VII UX | PASS | Unified Emulator & Simulator Dock shows platform/host mode, measured remote-Mac latency (`ms`), transport fallback warnings, live RGBA simulator viewport, touch forwarding, and `Back`/`Home`/`Rotate`/`Hot Reload`/`Shot` actions. |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> evidence ledger (`TASK-012-01`..`05`) with Gate G5 (M7) owner approval before M8. |

## 3. Architecture and components

- `crates/axion-runtime-mobile/src/ios.rs`: retains public host-capability & config types (`HostOs`, `IosHostCapabilities`, `IosBridgeTransport`, `RemoteMacBridgeConfig`, `IosCloudProvider`), eliminates blocking `std::process::Command` in favor of async `probe_ios_host_capabilities_async` + `detect_xcode_installation`, and removes the fabricated `ExpoSimulatorCloudAdapter` session ID (replacing it with explicit real-endpoint verification / `McpCloudIosClient`, closing Issue [#5](https://github.com/0xFE1C/AXION/issues/5)).
- `crates/axion-runtime-mobile/src/ios_runtime.rs`: `XcodeDetectionReport`, `XcodeInstallGuidance`, `IosSimulatorDevice`, `IosSimulatorState`, `IosInputTransport`, `IosToolOutcome`, `IosCommandBackend`, `LocalSimctlBackend` (async `tokio::process::Command` with timeout), `IosDeviceSession` (full `REQ-012-01`..`03` operations + Android-parity agent tools + S-05 latency metrics + dock RGBA frame capture).
- `crates/axion-runtime-mobile/src/ios_bridge.rs`: `NonMacIosPath`, `NonMacIosPlan`, `plan_non_macos_ios_paths`, `RemoteMacBridgeClient` (safe-Rust TCP JSON-RPC over SSH tunnel with S-05 latency measurement & disconnect recovery), `McpCloudIosClient` (real JSON-RPC `tools/call` MCP cloud device client with quota-exhausted handling), `LoopbackRemoteMacBridgeServer` & `LoopbackCloudMcpServer` for deterministic 3-OS CI tests.
- `crates/axion-services/src/tools.rs`: enables `ios_simulator` (`available: true`) in `NativeToolRegistry`.
- `ui/WorkbenchView.slint` & `ui/app.slint`: refines `Tab 5: Emulator` labels/telemetry to present both Android AVD and iOS Simulator / Remote-Mac SSH streams cleanly.

## 4. Data model and storage

- Remote-Mac bridges and verified cloud MCP sessions persist in `TABLE_RUNTIME_DEVICES` (`RuntimeDeviceKind::IosRemoteMacBridge`, `RuntimeDeviceKind::IosCloudAdapter`, `RuntimeDeviceKind::IosSimulator`) containing only opaque `secret_ref` handles — never raw SSH keys or API tokens.

## 5. Contracts

- **Remote-Mac Bridge JSON-RPC (over SSH local tunnel):** Newline-delimited JSON `{ "id", "method", "params" }` -> `{ "id", "ok", "result" | "error" }` supporting `simctl.list`, `simctl.boot`, `simctl.shutdown`, `simctl.install`, `simctl.launch`, `simctl.openurl`, `simctl.location`, `simctl.push`, `simctl.screenshot`, `simctl.record_video`, `input.tap`, `input.swipe`, `input.type`, `ui.hierarchy`, `logs.tail`.
- **Cloud Device MCP Contract:** Standard JSON-RPC 2.0 `tools/call` (`ios_cloud_start_session`, `ios_cloud_tap`, `ios_cloud_screenshot`) over TCP/HTTP; never returns a fabricated session ID without a live server response.
- **Untrusted Data Contract:** Every `IosToolOutcome::Executed` payload includes `"untrusted_data": true`, `"path"`, `"transport"`, and `"latency_ms"`.

## 6. Key decisions (ADR links)

- [ADR-0001 license](../../decisions/ADR-0001-license.md) (Apache-2.0; zero Apple redistribution; zero GPL-3.0 `AXe` bundling).
- [ADR-0002 crate layout](../../decisions/ADR-0002-crate-layout.md) (adapter isolation in `axion-runtime-mobile`).
- [ADR-0013 iOS control path](../../decisions/ADR-0013-ios-control-path.md) (`simctl` on macOS, remote Mac SSH in v1, cloud MCP adapter, cross-platform Android/web path, remove fabricated cloud adapter).

## 7. Test strategy

- `TST-012-01` (`AC-012-01`): `crates/axion-runtime-mobile/tests/ios_runtime_acceptance.rs` — Xcode detection + all `simctl` operations (`list`, `boot`, `shutdown`, `install`, `launch`, `openurl`, `location`, `push`, `screenshot`, `record_video`) and accurate simulator state transitions.
- `TST-012-02` (`AC-012-02`): Simulator Dock RGBA frame rendering, `IdbCompanion` input injection, and `REQ-012-02` §8 fallback to `SimctlScreenshotFallback` with visible warning.
- `TST-012-03` (`AC-012-03`): Android-parity agent tools (`tap`, `swipe`, `type_text`, `screenshot`, `ui_hierarchy`, `logs`) tagged `"untrusted_data": true`, permission gating, and `ClosestSimctlEquivalent` gap labeling when `idb_companion` is absent.
- `TST-012-04` (`AC-012-04`): Windows and Linux host plans return all 3 shipped paths (remote Mac SSH, cloud device MCP, cross-platform Android/web) with setup guidance, verified real MCP cloud session (plus honest error when offline/quota exhausted — zero fabricated IDs), and cross-platform path requiring zero Apple hardware.
- `TST-012-05` (`AC-012-05`): Missing Xcode / unaccepted Xcode license produces user-initiated install/license instructions, asserts `ships_apple_binaries == false` (`NFR-012-02`), and offers cloud Mac / remote Mac alternatives.
- `TST-012-06` (`AC-012-06`): `crates/axion-app/tests/ios_remote_mac_e2e_ui.rs` — Windows host connects to remote Mac over SSH bridge (`LoopbackRemoteMacBridgeServer`), measures S-05 latency (`< 250 ms`), boots an iPhone 16 Pro simulator, installs & launches an iOS app, performs agent `tap(195, 420)`, verifies UI hierarchy transition (`Ready` -> `Tapped 1`), and renders live iOS Simulator Dock inside `AppWindow` (`m7-ios-remote-mac-dock.png`).

## 8. Fallback implementations and degradation behavior

Every `REQ-012-01`..`05` §8 blocked path is implemented explicitly:
- `REQ-012-01`: Missing Xcode or unaccepted license -> returns `XcodeInstallGuidance` + offers remote-Mac SSH and cloud-device MCP paths.
- `REQ-012-02`: Input injection failure -> falls back to `SimctlScreenshotFallback` with explicit warning.
- `REQ-012-03`: Unavailable tool -> returns `IosToolOutcome::ClosestSimctlEquivalent` naming the exact `xcrun simctl` fallback and gap.
- `REQ-012-04`: SSH & cloud both unavailable -> guides SSH/MCP setup and preserves the cross-platform Android/web path (`CrossPlatformAndroidWeb`).
- `REQ-012-05`: Cannot install Xcode locally -> offers cloud Mac service with zero Apple binaries shipped.

## 9. Security and threat notes

- Untrusted simulator screenshots, accessibility trees, and unified logs carry `"untrusted_data": true` and never gain user authority.
- SSH private keys and cloud MCP tokens are referenced solely via opaque keychain `secret_ref` strings; never persisted in `redb` or logged.
- `AXe` (GPL-3.0) is strictly excluded from bundling/linking; Apple Xcode binaries are never redistributed.

## 10. Rollout, migration, rollback

- Uses existing `TABLE_RUNTIME_DEVICES` (`schema v1`, zero migration required).
- Removing the fabricated `ExpoSimulatorCloudAdapter` session ID is an explicit bug fix mandated by `ADR-0013` and GitHub Issue [#5](https://github.com/0xFE1C/AXION/issues/5).

## 11. Risks and mitigations

- **Private-API fragility (`idb_companion`):** isolated behind `IosInputTransport`; automatic fallback to `simctl` + screenshot polling prevents session breakage across Xcode updates.
- **Remote-Mac latency spikes:** every RPC measures RTT (`latency_ms`) and checks against the S-05 latency budget (`<= 250 ms`), surfacing a visible latency badge in the Dock.

## 12. Research references

- [R08 iOS runtime](../../research/findings/R08-ios-runtime.md) · [ADR-0013](../../decisions/ADR-0013-ios-control-path.md) · GitHub Issue [#5](https://github.com/0xFE1C/AXION/issues/5).
