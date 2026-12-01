# R08 - iOS Runtime

Status: **Researched**; local stub has material gaps and one license blocker.
Access date for all sources: 2026-12-01.

## 1. Findings

- Apple documents `simctl` only by pointing at `xcrun simctl help`; there is no public per-subcommand
  reference. The "Interacting with devices" page covers `devicectl` for physical devices. Screenshot,
  video, location, push, openurl, and privacy flags therefore rest on local `help` output - treat exact
  flags as **verify** on the installed Xcode.
- `idb` (MIT, v1.8.0) is explicitly designed for remote use: the companion runs on macOS and a Python
  client can run anywhere, using private frameworks (`FBSimulatorControl`). It is the strongest
  evidence that a remote-Mac bridge is viable.
- `cameroncooke/AXe` v2.2.0 is **GPL-3.0**. It may be called only if the user installed it; it must
  never be bundled or linked into Apache-2.0 AXION.
- `cameroncooke/XcodeBuildMCP` v2.7.1 is MIT and is a reasonable MCP surface for build/simctl work.
  `mobile-next/mobile-mcp` is Apache-2.0 but its "iOS simulators on Linux" claim contradicts its own
  Xcode requirement.
- **Legal:** the Xcode SLA forbids installing/running Apple software on non-Apple hardware, hosting it,
  and redistributing it; the macOS SLA allows limited additional copies in virtualization on Apple
  hardware for development/testing. Therefore: no macOS/iOS tooling on Linux or Windows, and no
  bundling of Apple binaries.

## 2. Version and license table

| Item | Version | License |
| --- | --- | --- |
| xcrun simctl (Xcode) | installed Xcode - verify | Proprietary; no redistribution |
| facebook/idb | 1.8.0 (2026-11-30) | MIT |
| cameroncooke/AXe | 2.2.0 (2026-11-25) | **GPL-3.0** (reject bundling) |
| cameroncooke/XcodeBuildMCP | 2.7.1 (2026-09-23) | MIT |
| mobile-next/mobile-mcp | main 2026-11-30 (tag verify) | Apache-2.0 |
| Maestro | active | Apache-2.0 |

## 3. Recommendation

- **Adopt:** `simctl` as the sole macOS primitive (list/boot/shutdown/install/launch/openurl/location/
  push/io); optional `idb` for remote/UI-tree work; XcodeBuildMCP (MIT) as an MCP surface.
- **Reject:** bundling or linking AXe (GPL-3.0); shipping Apple tooling; any macOS-on-Linux/Windows
  path.
- Non-macOS users get three paths: remote Mac over SSH (idb/CLI), cloud device through MCP, and a
  cross-platform framework tested on Android/web.

## 4. Local baseline gaps (`crates/axion-runtime-mobile/src/ios.rs`)

| Gap | Consequence |
| --- | --- |
| No Xcode/CLT path detection or version probe | Cannot state whether the runtime is usable |
| Blocking `std::process::Command` | UI-thread risk |
| No timeouts | A hung simctl call hangs the session |
| No screenshot/video/log capture | Agent tools missing |
| `ExpoSimulatorCloudAdapter` returns a fabricated id with no network call | Fake capability; must be removed or implemented |
| `idb_available` checks only `idb --help` | No companion check; false positives |

## 5. Risks and open questions

- `simctl io recordVideo`, `location`, and `push` flags are unverified against the installed Xcode.
- idb/XcodeBuildMCP rely on undocumented or private APIs and may break per Xcode release.
- Cloud device providers need a legal and availability review (open decision #11).
- Remote-Mac latency and authentication are unmeasured (S-05).

## 6. References

- Apple CLI reference: https://developer.apple.com/documentation/xcode/xcode-command-line-tool-reference
- Interacting with devices: https://developer.apple.com/documentation/xcode/interacting-with-devices-using-the-command-line
- Xcode SLA: https://www.apple.com/legal/sla/docs/xcode.pdf
- macOS SLA: https://www.apple.com/legal/sla/docs/macOSTahoe.pdf
- idb: https://github.com/facebook/idb and https://fbidb.io/
- AXe: https://github.com/cameroncooke/AXe and https://www.axe-cli.com/
- XcodeBuildMCP: https://github.com/cameroncooke/XcodeBuildMCP
- mobile-mcp: https://github.com/mobile-next/mobile-mcp
- Local: `crates/axion-runtime-mobile/src/ios.rs`, `tests/ios_cross_platform.rs`.

## 7. Acceptance bar

Requires a macOS run (or a documented remote-Mac run) proving boot/install/launch/tap, plus removal of
the fabricated cloud adapter. No iOS claim is made yet.
