# Implementation Plan - Feature 007 - Tool Registry, MCP, and ACP

Status: **Active (M3)** · Last updated: 2026-12-01
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADRs: [ADR-0008](../../decisions/ADR-0008-tool-mcp-acp.md), [ADR-0009](../../decisions/ADR-0009-sandbox-per-os.md)

## 1. Architecture & Components

- **Unified Tool Registry (`crates/axion-services/src/tools.rs`):**
  - Enforces all five mandatory declarations (`REQ-007-01`): non-empty unique `name`, validated JSON Schema (`type == "object"`, bounded depth/keys), `ActionCategory`, bounded `timeout_ms` (`1..=300_000`), and bounded `max_output_bytes` (`64..=1_048_576`). Rejects malformed/malicious schemas cleanly without panicking (`AC-007-01`, `AC-007-05`, `REQ-007-01` §8, `< 10 ms` registration `NFR-007-01`).
  - Exposes all 10 built-in tool families (`REQ-007-02`, `AC-007-02`): `filesystem`, `search`, `shell`, `git`, `http_fetch`, `browser`, `android`, `ios`, `document`, and `skill` — surfacing documented fallbacks and reason strings for platform tools scheduled in M5–M10 (`REQ-007-02` §8).
  - Deterministic labeled truncation (`NFR-007-02`) and untrusted-data envelope tagging (`NFR-007-04`, Constitution Art. III.2).
- **MCP Client Upgrade (`crates/axion-services/src/mcp.rs`, resolves GitHub Issue `#1`):**
  - Targets MCP protocol `2026-07-28` with `McpLifecycleMode::Auto` compatibility for `2025-11-25` and `2025-03-26` peers (`ADR-0008`).
  - Adds `_meta` propagation, strict JSON-RPC `id` response correlation (ignoring notifications and mismatched IDs), Streamable HTTP SSE (`text/event-stream`) + JSON response decoding, and bounded per-call `tokio::time::timeout`.
  - **Never trusts server-supplied annotations (`readOnlyHint`):** all MCP tools default to `ActionCategory::ExternalMcpWrite` (`mutates_external_state = true`) unless explicitly relaxed by host-side `McpServerOverride` / `McpToolOverride` (`REQ-007-03`, `AC-007-03`).
  - `McpHostManager`: fault-isolated multi-server host keeping healthy servers and built-in tools usable when any server crashes, returns malformed JSON, or times out (`AC-007-06`, `NFR-007-03`, `REQ-007-03` §8).
  - Per `ADR-0008`, AXION acts strictly as an MCP client (not an MCP server) in v1.
- **ACP External Agent Host (`crates/axion-services/src/acp.rs`):**
  - Hosts external agents over ACP v1 JSON-RPC (`stdio`) with host-side permission enforcement and `<= 1 s` `CancellationSignal` + process-tree termination (`AC-007-04`).
  - Automatic fallback to `subprocess/stream-json` with explicit `reduced_capability_label` when a binary does not speak ACP (`REQ-007-04` §8).

## 2. Test Mapping (`test-plan.json`)

| Test ID | AC | Verification File & Test Function |
| --- | --- | --- |
| `TST-007-01` | `AC-007-01` | `crates/axion-services/tests/tool_registry_mcp_acp.rs::tst_007_01_tool_registration_validates_five_declarations_under_10ms` |
| `TST-007-02` | `AC-007-02` | `crates/axion-services/tests/tool_registry_mcp_acp.rs::tst_007_02_registry_lists_all_ten_builtin_tool_families` |
| `TST-007-03` | `AC-007-03` | `crates/axion-services/tests/tool_registry_mcp_acp.rs::tst_007_03_mcp_stdio_and_streamable_http_sse_with_host_overrides` |
| `TST-007-04` | `AC-007-04` | `crates/axion-services/tests/tool_registry_mcp_acp.rs::tst_007_04_acp_hosts_external_agent_with_permissions_cancel_and_fallback` |
| `TST-007-05` | `AC-007-05` | `crates/axion-services/tests/tool_registry_mcp_acp.rs::tst_007_05_malicious_schema_fuzz_rejected_without_crash` |
| `TST-007-06` | `AC-007-06` | `crates/axion-services/tests/tool_registry_mcp_acp.rs::tst_007_06_failing_mcp_server_isolated_from_healthy_tools` |
