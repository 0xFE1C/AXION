# Tasks - Feature 011 - Android runtime (no Android Studio)

Status: **DONE (M6 — verified 2026-12-02, closes Issue [#4](https://github.com/0xFE1C/AXION/issues/4))**.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests

- [x] TASK-011-01 [P] Write acceptance tests for AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09 (`crates/axion-runtime-mobile/tests/android_runtime_acceptance.rs`, `crates/axion-app/tests/android_runtime_e2e_ui.rs`)  (AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09)
  - blocked by: none · verify: `cargo test -p axion-runtime-mobile && cargo test -p axion-app --test android_runtime_e2e_ui` · status: done

## Phase B - Preferred implementation

- [x] TASK-011-02 Implement preferred path for REQ-011-01, REQ-011-02, REQ-011-03, REQ-011-04, REQ-011-05, REQ-011-06, REQ-011-07, REQ-011-08 (`acceleration.rs`, `sdk_manager.rs`, `avd.rs`, `device_port.rs`, `frameworks.rs`, `android.rs`)  (REQ-011-01, REQ-011-02, REQ-011-03, REQ-011-04, REQ-011-05, REQ-011-06, REQ-011-07, REQ-011-08)
  - blocked by: TASK-011-01 · verify: `cargo test -p axion-runtime-mobile` · status: done

## Phase C - Fallback and degradation

- [x] TASK-011-03 Implement fallback and degradation paths from spec section 8 (resumable download + manual SDK fallback, software emulation + WiFi QR / USB fallback card, closest-ABI mismatch warning, gRPC -> scrcpy -> ADB screenshot polling warning, unsupported tool gap labeling, incompatible host JDK override, un-enforceable cap consent guard)  (REQ-011-01, REQ-011-02, REQ-011-03, REQ-011-04, REQ-011-05, REQ-011-06, REQ-011-07, REQ-011-08)
  - blocked by: TASK-011-02 · verify: `cargo test -p axion-runtime-mobile` · status: done

## Phase D - Integration and UI

- [x] TASK-011-04 Integrate Emulator Dock UI (`ui/WorkbenchView.slint`, `ui/app.slint`), mark `android_emulator` available in `NativeToolRegistry`, and enforce `PermissionPolicy` + `"untrusted_data": true` across all 15 tools  (AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09)
  - blocked by: TASK-011-02, TASK-011-03 · verify: `cargo test -p axion-app --test android_runtime_e2e_ui` · status: done

## Phase E - Hardening, docs, evidence

- [x] TASK-011-05 Evidence: fmt, clippy, tests, docs, traceability, screenshot `.specs/quality/evidence/m6/m6-android-emulator-dock.png`, ledger rows  (AC-011-01, AC-011-02, AC-011-03, AC-011-04, AC-011-05, AC-011-06, AC-011-07, AC-011-08, AC-011-09)
  - blocked by: TASK-011-04 · verify: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` · status: done

Task Definition of Done: code + tests + docs + traceability updated; clippy and fmt clean; AC evidence attached.
