# Tasks - Feature 012 - iOS runtime

Status: **DONE (M7 — verified 2026-12-02, closes Issue [#5](https://github.com/0xFE1C/AXION/issues/5))**.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-012-01 [P] Write acceptance tests for AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06 (`crates/axion-runtime-mobile/tests/ios_runtime_acceptance.rs`, `crates/axion-app/tests/ios_remote_mac_e2e_ui.rs`)  (AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06)
  - blocked by: none · verify: `cargo test -p axion-runtime-mobile --test ios_cross_platform --test ios_runtime_acceptance && cargo test -p axion-app --test ios_remote_mac_e2e_ui` · status: done

## Phase B - Preferred implementation

- [x] TASK-012-02 Implement preferred path for REQ-012-01, REQ-012-02, REQ-012-03, REQ-012-04, REQ-012-05 (`ios_runtime.rs`, `ios_bridge.rs`, `ios.rs` — async `tokio::process::Command` Xcode/`simctl` detection & lifecycle, `idb_companion` dual verification, Remote Mac SSH JSON-RPC client with S-05 RTT measurement, live Cloud MCP JSON-RPC 2.0 client removing fabricated IDs)  (REQ-012-01, REQ-012-02, REQ-012-03, REQ-012-04, REQ-012-05)
  - blocked by: TASK-012-01 · verify: `cargo test -p axion-runtime-mobile` · status: done

## Phase C - Fallback and degradation

- [x] TASK-012-03 Implement fallback and degradation paths from spec section 8 (user-initiated Xcode install & license guidance with `SHIPS_APPLE_BINARIES = false`, `SimctlScreenshotFallback` warning, `ClosestSimctlEquivalent` tool gap labeling, three non-macOS paths keeping `CrossPlatformAndroidWeb` ready with zero Apple hardware, honest cloud quota-exhausted error)  (REQ-012-01, REQ-012-02, REQ-012-03, REQ-012-04, REQ-012-05)
  - blocked by: TASK-012-02 · verify: `cargo test -p axion-runtime-mobile` · status: done

## Phase D - Integration and UI

- [x] TASK-012-04 Integrate iOS Simulator / Remote-Mac SSH Dock UI (`ui/WorkbenchView.slint`, `ui/app.slint`), enable `ios_simulator` in `NativeToolRegistry`, enforce `PermissionPolicy` + `"untrusted_data": true` across all iOS tools  (AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06)
  - blocked by: TASK-012-02, TASK-012-03 · verify: `cargo test -p axion-app --test ios_remote_mac_e2e_ui` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-012-05 Evidence: fmt, clippy, tests, docs, traceability, screenshot `.specs/quality/evidence/m7/m7-ios-remote-mac-dock.png`, ledger rows  (AC-012-01, AC-012-02, AC-012-03, AC-012-04, AC-012-05, AC-012-06)
  - blocked by: TASK-012-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
