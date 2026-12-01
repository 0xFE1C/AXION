# Implementation Plan - Feature 010 - Embedded Browser and Web Testing

Status: **Active (M5)** · Last updated: 2026-12-02
Milestone: M5 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADRs: [ADR-0010](../../decisions/ADR-0010-embedded-browser-cdp.md), [ADR-0008](../../decisions/ADR-0008-tool-mcp-acp.md), [ADR-0009](../../decisions/ADR-0009-sandbox-per-os.md), [ADR-0026](../../decisions/ADR-0026-remove-l6-l7.md)
Closes: GitHub Issue [#3](https://github.com/0xFE1C/AXION/issues/3)

## 1. Summary and Approach

Per `ADR-0010`, M5 makes **managed Chromium driven over Chrome DevTools Protocol (CDP)** the primary browser backend (`BrowserBackend::ChromiumCdp`), resolving baseline defect Issue `#3` (where the M0 compositor defaulted to Wry while `cdp.rs` and `picker.rs` assumed CDP). Installed Chrome/Edge/Chromium serves as the labeled automatic fallback (`REQ-010-08`), and `WryChild` remains an explicitly labeled no-CDP fallback.

To avoid adding heavyweight or unvetted external crates while keeping `unsafe_code = "deny"`, `axion-runtime-browser` implements a 100% safe-Rust RFC 6455 WebSocket CDP client (`ws_cdp.rs`) directly over `tokio::net::TcpStream`, `ring` (`SHA1` handshake + CSPRNG masking), and `base64` (all already present in `Cargo.lock`). The exact same CDP client drives both real Chromium `--remote-debugging-port=0` instances and our deterministic loopback RFC 6455 CDP test server across Linux, Windows, and macOS CI.

> **ADR-0026 Boundary:** Browser automation in M5 is strictly for building, inspecting, and testing the user's web applications. AXION never uses browser automation for provider account login, cookie capture, `localStorage`-token capture, or `storageState` extraction.

## 2. Constitution Check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Docked controllable browser with 5-viewport responsive matrix, flow replay/export, and dev-server live refresh. |
| II Architecture | PASS | `axion-runtime-browser` owns Chromium lifecycle, CDP WebSocket client, screencast/input, responsive matrix, flows, and dev-server detector; `axion-core` stays pure. |
| III Security | PASS | One isolated profile per workspace (`NFR-010-03`), domain rules tied to `PermissionPolicy`, all page outputs tagged `"untrusted_data": true` (`NFR-010-04`), blind credential injection by name only, instant user takeover. |
| IV Connectivity | PASS | Strictly honors `ADR-0026` — zero provider cookie/web-account capture. |
| V Quality | PASS | Every AC (`AC-010-01..09`) mapped to deterministic tests (`TST-010-01..09`), including 720p >= 24 fps & < 100 ms input latency measurement. |
| VI Supply chain | PASS | Zero new external crate dependencies added to `Cargo.lock`. |
| VII UX | PASS | Browser Dock displays visible `AI is controlling` banner, one-click `Take Over`, fallback backend badge, manual URL bar, Refresh button, Pick & Edit toggle, and live viewport frame. |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> Issue `#3` closed -> ledger -> G5 (M5) stop gate. |

## 3. Architecture and Components

- **Chromium Manager & Fallback (`crates/axion-runtime-browser/src/manager.rs`):**
  - Consent-gated managed Chrome for Testing lookup/launch with strictly one isolated `--user-data-dir` per workspace (`NFR-010-03`).
  - Automatic fallback to installed Chrome / Edge / Chromium labeled as fallback (`REQ-010-08`), or structured install guidance + issue link when none exists (`REQ-010-08` §8).
- **Safe-Rust RFC 6455 CDP WebSocket Client & Screencast/Input Engine (`crates/axion-runtime-browser/src/ws_cdp.rs`, `cdp.rs`, `compositor.rs`):**
  - Updates `BrowserBackend` to include `ChromiumCdp` as primary (`ADR-0010`), resolving Issue `#3`.
  - Full CDP tool surface (`REQ-010-02`): `navigate`, `back`, `forward`, `click`, `type_text`, `press_key`, `hover`, `scroll`, `select`, `upload`, `wait_for`, `screenshot`, `ax_snapshot` (`Accessibility.getFullAXTree`), `dom_query`, `console_logs`, `network_logs`, `tabs`, and permission-gated `eval_script` / `cookies` / `storage` with partial-domain degradation labeling (`REQ-010-02` §8).
  - Screencast streaming (`Page.startScreencast` + `Page.screencastFrameAck` -> `BrowserRgbaFrame`), mouse/keyboard/wheel/IME input forwarding (`Input.imeSetComposition`), 720p `>= 24 fps` + `< 100 ms` latency telemetry, and automatic resolution/fps step-down warning if budget missed (`REQ-010-06` §8).
  - Safety controller (`BrowserSafetyController`): visible `AI is controlling` indicator, domain allowlist/permission gating, `"untrusted_data": true` tagging, click-to-takeover, and fresh-tab handover fallback (`REQ-010-05` §8).
- **Responsive Matrix & Layout Auditor (`crates/axion-runtime-browser/src/responsive.rs`):**
  - 5 standard profiles (`375px`, `768px`, `1024px`, `1440px`, `1920px`) + custom profile support (DPR, touch, UA, orientation), single-command capture + layout-issue report (horizontal overflow, clipped elements, small touch targets), and per-profile skip-with-reason fallback (`REQ-010-03` §8).
- **Flow Recorder, Replay & Blind Vault (`crates/axion-runtime-browser/src/flows.rs`):**
  - Records/replays login/form/checkout steps, exports Playwright/TS test scripts, resolves test credentials strictly by `secret_ref_name` from `SecretStore` without ever returning values to the agent, and captures redacted replay traces with retry waits on flaky selectors (`REQ-010-04` §8).
- **Dev-Server Detector & File-Change Auto-Refresh (`crates/axion-runtime-browser/src/devserver.rs`):**
  - Strips ANSI codes and detects local dev-server URLs (`localhost` / `127.0.0.1`) from Vite, Next.js, Trunk, Webpack, Cargo, and generic stdout; triggers CDP `Page.reload` on workspace file hash change; falls back to manual URL + Refresh button (`REQ-010-07` §8).
- **Browser Dock UI & Tool Registry (`ui/WorkbenchView.slint`, `ui/app.slint`, `crates/axion-services/src/tools.rs`):**
  - Surfaces visible `AI is controlling` badge, `Take Over` button, fallback browser indicator, Refresh button, and viewport/matrix summary in Workbench Browser Dock; unlocks `ToolFamily::Browser` tools in `NativeToolRegistry`.

## 4. Test Mapping (`test-plan.json`)

| Test ID | AC | Verification File & Test Function |
| --- | --- | --- |
| `TST-010-01` | `AC-010-01` | `crates/axion-runtime-browser/tests/embedded_browser_acceptance.rs::tst_010_01_managed_chromium_consent_and_cdp_dock_streaming` |
| `TST-010-02` | `AC-010-02` | `crates/axion-runtime-browser/tests/embedded_browser_acceptance.rs::tst_010_02_agent_browser_tools_cover_full_cdp_surface_with_permissions` |
| `TST-010-03` | `AC-010-03` | `crates/axion-runtime-browser/tests/embedded_browser_acceptance.rs::tst_010_03_responsive_matrix_captures_five_viewports_and_layout_report` |
| `TST-010-04` | `AC-010-04` | `crates/axion-runtime-browser/tests/embedded_browser_acceptance.rs::tst_010_04_flow_record_replay_export_and_blind_vault_credentials` |
| `TST-010-05` | `AC-010-05` | `crates/axion-runtime-browser/tests/embedded_browser_acceptance.rs::tst_010_05_safety_isolation_ai_indicator_and_instant_user_takeover` |
| `TST-010-06` | `AC-010-06` | `crates/axion-runtime-browser/tests/embedded_browser_acceptance.rs::tst_010_06_screencast_720p_24fps_and_input_latency_under_100ms` |
| `TST-010-07` | `AC-010-07` | `crates/axion-runtime-browser/tests/embedded_browser_acceptance.rs::tst_010_07_devserver_url_detection_opens_and_refreshes_on_change` |
| `TST-010-08` | `AC-010-08` | `crates/axion-runtime-browser/tests/embedded_browser_acceptance.rs::tst_010_08_installed_browser_fallback_and_missing_browser_guidance` |
| `TST-010-09` | `AC-010-09` | `crates/axion-app/tests/embedded_browser_e2e_ui.rs::tst_010_09_agent_builds_page_tests_five_viewports_logs_in_and_reports_issues` |
