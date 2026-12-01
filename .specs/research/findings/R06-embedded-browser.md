# R06 - Embedded Browser

Status: **In progress** - architecture and protocol surface verified from primary sources; frame-rate and
latency feasibility **unmeasured** (needs S-02/S-03).
Access date for all sources: 2026-12-01.

## 1. Questions

Can AXION show and control a browser inside a Slint dock, with agent tools, responsive testing, flow
recording, safety, and fallbacks, at >= 24 fps / 720p and < 100 ms input?

## 2. Evidence

- The CDP surface is sufficient for the spec. From the official protocol JSON (v1.3,
  `ChromeDevTools/devtools-protocol`, `json/browser_protocol.json`):
  - Screencast: `Page.startScreencast`, `Page.screencastFrame`, `Page.screencastFrameAck`
    (format/quality/maxWidth/maxHeight/everyNthFrame/maxFramesInFlight; experimental).
  - Input: `Input.dispatchMouseEvent`, `Input.dispatchKeyEvent`, `Input.dispatchTouchEvent`.
  - Accessibility: `Accessibility.getFullAXTree` (experimental).
  - Emulation: `Emulation.setDeviceMetricsOverride` (mobile, deviceScaleFactor, screenOrientation).
  - Tabs: `Target.getTargets`, `createTarget`, `attachToTarget`.
  - Network/logs: `Network.enable`; cookies/storage: `Storage.getCookies/setCookies/clearDataForOrigin`;
    init scripts: `Page.addScriptToEvaluateOnNewDocument`.
- Chrome for Testing stable is **158.0.8127.88** (r1727472), with a published known-good-versions JSON
  and per-platform builds including `chrome-headless-shell`.
- Per-workspace isolation is achievable with a separate `--user-data-dir` and browser process.
- Local code check: `cdp.rs` implements console/network capture but has **no** screencast, input
  dispatch, AX tree, emulation, tabs, or cookie handling. The frame path in the spec is unimplemented.
- **Local architecture conflict:** `compositor.rs::select_compositing_backend` chooses `WryChild` as
  primary and `CefOsr` as fallback, but `cdp.rs`/`picker.rs` assume CDP (navigate, Runtime.evaluate,
  init scripts). Wry (WebView2/WKWebView/WebKitGTK) does not speak CDP, so the coded diagnostics and
  picker cannot run on the Wry primary. ADR-0010 must be revised.

## 3. Versions and licenses (verify at clone/install time)

| Component | Version | License | Confidence |
| --- | --- | --- | --- |
| chromiumoxide | 0.9.1 (2026-02-25) | MIT OR Apache-2.0 | crates.io metadata |
| @playwright/mcp | 0.0.86 | Apache-2.0 | npm + repository LICENSE |
| wry | 0.58.2 (2026-11-26) | Apache-2.0 OR MIT | crates.io metadata |
| Servo | 0.8.0 | MPL-2.0 | repository LICENSE |
| CEF | untagged master | BSD-3-Clause (text); GitHub reports NOASSERTION | license text read |
| Chrome for Testing | 158.0.8127.88 | Chromium BSD-3-Clause; artifact redistribution terms **verify** | official site |

## 4. Recommendation

- **Primary: managed Chromium + CDP** via `chromiumoxide` 0.9.1. Download Chrome for Testing with
  consent, launch with a per-workspace `--user-data-dir`, stream
  `Page.startScreencast` frames into the existing `BrowserRgbaFrame` latest-frame-wins contract,
  dispatch `Input.*`, read `Accessibility.getFullAXTree`, and use `Emulation.*` for the responsive
  matrix.
- **Fallback: wry child window** for cheap embedding with no download; clearly label the reduced
  control surface (no CDP diagnostics) and keep the managed-Chromium path available.
- **Reject:** CEF (large custom build pipeline, no advantage over CfT) and Servo (no CDP parity;
  embedding is not a product substitute).
- Implement click-to-takeover (stop injection, hand focus, show a banner) and bot-challenge detection
  with an "open in system browser" action that resumes afterwards.

## 5. Local baseline gaps

| Gap | Evidence |
| --- | --- |
| Frame path missing | no screencast in `crates/axion-runtime-browser/src/cdp.rs` |
| Input/AX/emulation/tabs/cookies missing | same |
| Compositor primary contradicts CDP assumptions | `crates/axion-runtime-browser/src/compositor.rs` |
| No takeover/challenge flow | feature 010 has no implementation yet |

## 6. Risks and open questions

- **Unmeasured feasibility:** JPEG frames at 720p are roughly 60-150 KB; base64 adds ~33%. The likely
  bottleneck is encode/base64/JSON parse, not the socket. 24 fps and < 100 ms RTT are plausible on
  loopback but must be measured in S-02/S-03.
- Bot challenges: a managed Chromium is fingerprintable; a real Chrome build with a persistent
  profile helps but is not a guarantee. Document as a limitation with a shipped fallback.
- Chrome for Testing redistribution terms and the CEF SPDX identifier need confirmation.
- Reference hardware (open decision #7) is required before budgets are meaningful.
- ADR-0010/0011 must be revised to match the CDP-primary decision (see ADR notes in the plan).

## 7. References

- Chrome DevTools Protocol, https://chromedevtools.github.io/devtools-protocol/ (protocol JSON
  `ChromeDevTools/devtools-protocol` v1.3), accessed 2026-12-01.
- Chrome for Testing, https://googlechromelabs.github.io/chrome-for-testing/, accessed 2026-12-01.
- chromiumoxide, https://github.com/mattsse/chromiumoxide and https://crates.io/crates/chromiumoxide.
- Playwright MCP, https://github.com/microsoft/playwright-mcp.
- wry, https://github.com/tauri-apps/wry.
- Servo, https://github.com/servo/servo.
- CEF, https://github.com/chromiumembedded/cef.
- Local: `crates/axion-runtime-browser/src/{cdp,compositor,picker}.rs`, `ui/WorkbenchView.slint`.

## 8. Acceptance bar

Complete when S-02/S-03 measure the frame path and input latency against the budgets and
ADR-0010/0011 are revised. Until then this finding stays **In progress**; no performance claim is made.
