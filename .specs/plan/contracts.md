# Contracts (G3 Draft)

Status: **Draft for G3 approval** · Last updated: 2026-12-01
Related: [architecture](architecture.md), [data model](data-model.md), ADR-0004/0005/0006/0008/0009/0011.

## 1. Rules

- Every external effect sits behind a trait with a preferred and a boring fallback (Constitution II.6).
- Contracts are versioned; a breaking change requires an ADR and a migration path.
- Untrusted data (model output, tool/web/document/MCP content) never crosses into instructions or
  permissions. No secret crosses a contract boundary.
- Errors are typed (`thiserror` in libraries) and mapped to `AXION_ERR_*` codes with a user action.

## 2. Ports

| Port | Core methods | Preferred | Fallback |
| --- | --- | --- | --- |
| `ProviderPort` | `stream(request) -> events`, `cancel()` | HTTP adapter per protocol | deterministic mock / Ollama |
| `AuthResolver` | `resolve(provider, account, level) -> Credential`, `probe()` | keychain + refresh | manual capture (session memory) |
| `StorePort` | `append_event`, `read_view`, `export/import`, `backup` | redb | JSON export |
| `SearchPort` | `index`, `query` | tantivy | linear scan |
| `ToolPort` | `schema`, `permission_class`, `timeout`, `invoke` | native tool | disabled with reason |
| `McpClient` | `connect`, `list`, `call`, `cancel` | rmcp 3.12 (2026-07-28) | 2025-11-25 mode |
| `AcpClient` | `session`, `permission`, `cancel` | ACP v1 crate | subprocess/stream-json |
| `SandboxPort` | `probe() -> Tier`, `run(command, policy)` | OS confinement | Full Access with disclosure |
| `SurfacePort` | `frames`, `input`, `resize`, `takeover` | CDP / gRPC / simctl | screenshot polling |
| `BrowserPort` | `navigate`, `act`, `inspect`, `screenshot`, `stream` | managed Chromium/CDP | installed browser |
| `DevicePort` | `install`, `launch`, `tap`, `type`, `screenshot`, `hierarchy`, `logs` | emulator gRPC/simctl | scrcpy / adb / remote Mac |
| `DocumentEngine` | `create`, `edit`, `preview`, `round_trip` | native Rust | isolated LibreOffice |
| `SttPort` | `transcribe(audio) -> text` | local STT | cloud with consent / text input |
| `UpdatePort` | `verify`, `install`, `rollback` | signed updater | manual download |
| `TelemetryPort` | `record(event)` | opt-in only | disabled |

## 3. Canonical types

```
Message { id, role, parts, usage, model, provider, level, ts }
Part = Text | Reasoning | ToolCall | ToolResult | Image | Usage | Error | Opaque(provider, blob)
Event = TextDelta | ReasoningDelta | ToolCallDelta | ToolCallReady | ToolResult
      | UsageUpdate | ErrorEvent | Done
ToolDef { name, description, schema, permission_class, timeout_ms, output_limit, annotations }
Usage { input_tokens, output_tokens, cached_tokens, cost_estimate, provider_raw }
Capability { tools, vision, reasoning_effort, context_window, caching, streaming }
```

Rules: tool call ids are unique per turn; reasoning payloads that must be echoed are preserved
byte-identical; usage is recorded even on errors when the provider reports it; unknown events map to
`ErrorEvent` with the raw payload.

## 4. Auth ladder types

```
Level = L0..L7
LevelStatus = official | tolerated | unofficial | fragile | untested | n/a
Credential { provider, account, level, kind, secret_ref, expires_at }
Health { level, status, last_probe, reason, next_action }
Disclosure { level, reuse, tos_risk, quota_risk, breakage_notice }
```

Rules: `secret_ref` is a keychain handle, never a value; a non-official level requires a recorded
disclosure before first use; rotation is quota-only (ADR-0022); the serving account is visible.

## 5. Capability file

```
CapabilityFile {
  schema, revision, issued_at, expires_at,
  levels: { provider: [ { level, enabled, status, source, constants } ] },
  fingerprints: { provider: versioned_headers },
  browser: { chrome_for_testing_version, mirrors },
  shim_rules: [ { id, version, endpoints, selectors, transforms } ],
  signature: Ed25519
}
```

Rules: verify signature before use; reject a lower revision; invalid/expired files never replace a
verified cache; offline uses cache then compiled-in defaults.

## 6. Shim and adapter schemas

- Shim rule: `id`, `provider`, `endpoints`, `request_headers`, `cookies`, `sse_selectors`, `transforms`,
  `challenge_selectors`. Data only; no code.
- Custom adapter: `id`, `version`, `base_url`, `method`, `headers_template`, `body_template`,
  `response_map`, `stream_map`. Declarative and bounded; no secrets in exports.
- Both are rejected on schema/signature failure with a specific error and a fallback to the last
  known good definition.

## 7. Event and error codes

- Event kinds: `message`, `tool_call`, `tool_result`, `approval`, `permission`, `checkpoint`,
  `usage`, `error`, `degradation`, `level_switch`, `rotation`, `audit`.
- Error codes: `AXION_ERR_BOOT_TIMEOUT`, `AXION_ERR_COMPACTION_FAILED`, `AXION_ERR_DAG_CYCLE`,
  `AXION_ERR_WORKTREE_CONFLICT`, `AXION_ERR_PERMISSION_DENIED`, `AXION_ERR_CRITIQUE_EXHAUSTED`,
  `AXION_ERR_MCP_TRANSPORT`, `AXION_ERR_HOOK_DENIED`, plus adapter, sandbox, and surface codes.
- Each code maps to a user-facing message and a next action (no dead ends).

## 8. Versioning

- Every contract has a schema version; serialized payloads carry it.
- A consumer that sees an unknown version fails closed with an actionable error.
- Provider/MCP/ACP protocol revisions are pinned in the plan and recorded in the reference registry.
- Contract tests name the AC they verify; fixtures are recorded and replayed in CI.
