# Implementation Plan - Feature 024 - Provider Connection Playbooks

Status: **Active (M3)** · Last updated: 2026-12-01
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADRs: [ADR-0007](../../decisions/ADR-0007-subscription-ladder-fingerprints.md), [ADR-0021](../../decisions/ADR-0021-capability-file.md), [ADR-0026](../../decisions/ADR-0026-remove-l6-l7.md)

## 1. Summary and Approach

All nine static provider playbooks under [`.specs/plan/providers/`](../../plan/providers/README.md) are parsed, validated, secret-scanned, and surfaced to the Connection Center UI via `PlaybookRegistry` in `crates/axion-providers/src/playbooks.rs`, version-pinned to the signed [`CapabilityFile`](../../decisions/ADR-0021-capability-file.md).

## 2. Components

- **`PlaybookRegistry` (`crates/axion-providers/src/playbooks.rs`):**
  - Loads all 9 playbooks (`openai-chatgpt`, `anthropic-claude`, `google-gemini-antigravity`, `github-copilot`, `openrouter`, `token-harbor`, `ollama`, `kimi-moonshot`, `zai-glm`).
  - Validates required sections (products, L0–L5 table, credential locations, verification, fallback, disclosure, primary sources with access dates).
  - Enforces `ADR-0026` permanent exclusion: scans every playbook to verify zero cookie, `localStorage`-token, `storageState`, or L6/L7 supported paths exist, Antigravity is labeled ACP/L3-only (token extraction prohibited), and Kimi/Z.ai are labeled supported but not release-blocking in v1 (`AC-024-02`, `AC-024-05`, `AC-024-06`, `AC-024-07`).
  - Runs secret scan over all playbook text (`AC-024-04`, `NFR-024-03`).
  - Provides bounded `< 60 s` verification runner (`NFR-024-02`) and Moonshot/Kimi + Z.ai/GLM contract fixture streaming tests (`AC-024-03`).
- **Connection Center UI (`ui/SettingsView.slint`, `ui/app.slint`):**
  - Renders playbook status badge, release-blocking vs non-blocking label, last-verified date, instructions card, try-next-level action, and wire-it-yourself shortcut (`REQ-024-05`).

## 3. Test Mapping (`test-plan.json`)

| Test ID | AC | Verification File & Test Function |
| --- | --- | --- |
| `TST-024-01` | `AC-024-01` | `crates/axion-providers/tests/provider_playbooks_acceptance.rs::tst_024_01_all_playbooks_have_required_sections_and_l0_l5_matrix` |
| `TST-024-02` | `AC-024-02` | `crates/axion-providers/tests/provider_playbooks_acceptance.rs::tst_024_02_kimi_and_zai_only_api_device_cli_exclude_cookies` |
| `TST-024-03` | `AC-024-03` | `crates/axion-providers/tests/provider_playbooks_acceptance.rs::tst_024_03_moonshot_and_glm_fixtures_stream_normalized_events` |
| `TST-024-04` | `AC-024-04` | `crates/axion-providers/tests/provider_playbooks_acceptance.rs::tst_024_04_playbooks_pass_secret_scan` |
| `TST-024-05` | `AC-024-05` | `crates/axion-app/tests/connection_center_ui.rs::tst_024_05_connection_center_renders_release_list_and_nonblocking_kimi_zai` |
| `TST-024-06` | `AC-024-06` | `crates/axion-providers/tests/provider_playbooks_acceptance.rs::tst_024_06_antigravity_and_zai_label_prohibited_and_compliant_paths` |
| `TST-024-07` | `AC-024-07` | `crates/axion-providers/tests/provider_playbooks_acceptance.rs::tst_024_07_zero_cookie_jwt_storagestate_or_l6_l7_across_all_playbooks` |
