# Baseline Test Report (M0-04)

Date: 2026-12-01 · Branch: `main` · Baseline commit: `d0fb4f7`
Host: Linux x86_64 · AMD Ryzen 5 5600H (6C/12T) · 15 GiB RAM (vs A-037 8-core / 16 GB reference hardware)
Toolchain: `rustc 1.100.0 (0ef1bc386 2026-11-09)` · `cargo 1.100.0` · `rustfmt 1.11.0` · `clippy 0.1.100`

Raw log artifact: [m0-04-baseline-tests.log](evidence/m0-04-baseline-tests.log)

## 1. Gate Summary

| Check | Command | Exit Code | Result | Evidence |
| --- | --- | ---: | --- | --- |
| Format | `cargo fmt --check` | 0 | Pass (0 diffs) | [m0-02-lint-policy.txt](evidence/m0-02-lint-policy.txt) |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` | 0 | Pass (0 warnings) | [m0-02-lint-policy.txt](evidence/m0-02-lint-policy.txt) |
| Workspace tests | `cargo test --workspace --no-fail-fast` | 0 | **35 passed, 0 failed, 0 ignored** | [m0-04-baseline-tests.log](evidence/m0-04-baseline-tests.log) |
| Security audit | `cargo audit` | 0 | Pass (0 vulns, 0 unsound; 7 transitive unmaintained warnings) | [m0-02-lint-policy.txt](evidence/m0-02-lint-policy.txt) |
| SDD validator | `python3 scripts/validate_specs.py` | 0 | Pass (0 errors; 10 legacy A-011 warnings cleaned in M0-11) | CI run `46584149405` |
| Supply chain (`cargo-deny`) | `cargo deny check` | Pending re-run | Initial CI run failed on `rust-lang/advisory-db` URL typo; fixed to `rustsec/advisory-db` | Verified in M0-03/M0-12 CI |

## 2. Per-Crate Test Results

| Crate | Passed | Failed | Ignored | Exec Time (s) | Integration Test Targets |
| --- | ---: | ---: | ---: | ---: | --- |
| `axion-app` | 13 | 0 | 0 | 18.20 | `asset_manifest_verify` (3), `boot_stepper` (2), `home_view_shell` (1), `mission_control` (1), `onboarding_flow` (1), `responsive_layout` (1), `settings_model_manager` (1), `startup_benchmark` (1), `theme_components` (1), `workbench_split_pane` (1) |
| `axion-codegraph` | 1 | 0 | 0 | 0.15 | `codegraph_engine` (1) |
| `axion-core` | 6 | 0 | 0 | 6.84 | `agent_teams_blackboard` (1), `context_virtualization` (1), `durable_dag_worktree` (1), `e2e_soak_and_recovery` (1), `extensibility_and_automations` (1), `mcp_client` (1) |
| `axion-providers` | 5 | 0 | 0 | 0.24 | `anthropic_messages` (1), `openai_chat` (3), `responses_and_gemini` (1) |
| `axion-runtime-browser` | 2 | 0 | 0 | 0.00 | `browser_compositing` (1), `element_picker_sourcemap` (1) |
| `axion-runtime-desktop` | 1 | 0 | 0 | 0.13 | `desktop_safety_and_a11y` (1) |
| `axion-runtime-mobile` | 2 | 0 | 0 | 0.27 | `android_avd` (1), `ios_cross_platform` (1) |
| `axion-runtime-office` | 1 | 0 | 0 | 0.14 | `office_pipeline` (1) |
| `axion-storage` | 4 | 0 | 0 | 0.20 | `storage_contract` (4) |
| **Total** | **35** | **0** | **0** | **26.17** | **27 integration test files + 0 unit/doc test failures** |

Compilation time (`test` profile cold after `postcard` feature update): `4m 18s`.

## 3. Baseline Remediation Notes

- **Supply-chain fix (M0-02):** `postcard` in `Cargo.toml` had default features enabled, pulling in `heapless 0.7.17` (9 RustSec `unsound` advisories: `RUSTSEC-2026-0574`..`0582`) and `atomic-polyfill` (`RUSTSEC-2023-0089`). Setting `default-features = false` while keeping `features = ["alloc"]` eliminated all 9 unsound advisories without changing runtime behavior.
- **No test breakage required patching** to obtain a clean local Linux baseline; all 35 existing tests passed unmodified.

## 4. Filed Issues for R00 §8 Baseline Defects

Passing baseline tests confirm existing smoke/unit harnesses compile and run, **not** that the eight defects identified in [R00 §8](../research/findings/R00-baseline-audit.md) are fixed. Each defect is tracked as an open GitHub issue on `0xFE1C/AXION`:

| Area | Defect Summary (R00 §8) | Finding | Target | Issue |
| --- | --- | --- | --- | --- |
| MCP client | Protocol `2025-03-26`, no `_meta`/SSE/correlation/timeout, trusts `readOnlyHint` | R04 | Feature 007 (M3) | [#1](https://github.com/0xFE1C/AXION/issues/1) |
| Codegraph | Bare-name call edges, stale edges never pruned, full re-read/hash each run | R12 | Feature 018 (M10) | [#2](https://github.com/0xFE1C/AXION/issues/2) |
| Browser | Wry primary mismatches CDP/picker assumptions; no screencast/input/AX | R06 | Feature 010 (M5) | [#3](https://github.com/0xFE1C/AXION/issues/3) |
| Android | Windows hypervisor hardcoded WHPX; no provisioning/license/checksum/QR | R07 | Feature 011 (M6) | [#4](https://github.com/0xFE1C/AXION/issues/4) |
| iOS | No Xcode detection, blocking `std::process`, fabricated cloud adapter ID | R08 | Feature 012 (M7) | [#5](https://github.com/0xFE1C/AXION/issues/5) |
| Safety / Kill switch | Flips `AtomicBool` only; never terminates process tree | R09 | Feature 008 (M2/M4) | [#6](https://github.com/0xFE1C/AXION/issues/6) |
| Storage | No backup before migration, restore swallows errors, double postcard decode | R10 | Feature 003 (M0-07) | [#7](https://github.com/0xFE1C/AXION/issues/7) |
| Transcript UI | Eager `for` loop inside `Flickable`, not virtualized with `ListView` | R05 | Feature 009 (M0-06) | [#8](https://github.com/0xFE1C/AXION/issues/8) |
