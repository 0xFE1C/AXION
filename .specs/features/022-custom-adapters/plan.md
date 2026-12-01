# Implementation Plan - Feature 022 - Custom Adapters

Status: **Active (M3)** · Last updated: 2026-12-01
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADR: [ADR-0024](../../decisions/ADR-0024-custom-adapter-format.md)

## 1. Architecture & Components

- `crates/axion-providers/src/custom_adapter.rs`:
  - `CustomAdapterDefinition`: declarative JSON schema (`version`, `provider_id`, `display_name`, `base_url`, `method`, `header_templates`, `body_template`, `response_text_path`, `stream_event_text_path`, `stream_done_sentinel`, `secret_ref`, `timeout_ms`). Zero arbitrary code execution (`NFR-022-02`).
  - Bounded template & path evaluator (`evaluate_body_template`, `evaluate_headers`, `extract_json_path`) enforcing maximum recursion depth (`16`), output size (`64 KiB`), and safe passthrough fallback if an unsupported transform is supplied (`ADR-0024`).
  - `export_json_redacted` / `import_json_validated`: strips any accidental inline secrets, reports removed keys (`REQ-022-02` §8, `NFR-022-01`), and prevents invalid adapters from crashing the gateway (`NFR-022-03`).
  - `prefill_wire_it_yourself(provider_id)`: returns the last-known-good declarative template for broken built-in providers (OpenAI, Anthropic, Gemini, Kimi/Moonshot, Z.ai/GLM, OpenRouter, Ollama) or closest template + docs link (`REQ-022-03` §8).
  - `CustomAdapterEngine`: persists definitions in `AxionStore` (`TABLE_META`, zero secrets), executes live streaming tests with bounded timeouts (`NFR-022-04`) naming the exact failing step (`validate`, `build_request`, `connect`, `http_status`, `stream_parse`, `response_map`), and streams turns cleanly across restarts (`AC-022-04`).

## 2. Test Mapping (`test-plan.json`)

| Test ID | AC | Verification File & Test Function |
| --- | --- | --- |
| `TST-022-01` | `AC-022-01` | `crates/axion-providers/tests/custom_adapters_acceptance.rs::tst_022_01_custom_adapter_live_test_streams_and_names_failing_step` |
| `TST-022-02` | `AC-022-02` | `crates/axion-providers/tests/custom_adapters_acceptance.rs::tst_022_02_custom_adapter_export_strips_secrets_and_roundtrips` |
| `TST-022-03` | `AC-022-03` | `crates/axion-providers/tests/custom_adapters_acceptance.rs::tst_022_03_broken_builtin_prefills_last_known_good_template` |
| `TST-022-04` | `AC-022-04` | `crates/axion-providers/tests/custom_adapters_acceptance.rs::tst_022_04_custom_adapter_persists_and_streams_across_restart` |
