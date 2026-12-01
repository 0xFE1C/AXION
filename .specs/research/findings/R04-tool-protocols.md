# R04 - Tool Protocols (MCP, ACP, Agent Skills)

Status: **Covered** for protocol facts; local implementation has material defects (table below).
Access date for all sources: 2026-12-01.

## 1. Questions

Which MCP and ACP revisions must AXION implement, over which transports, with what permission and
cancellation semantics; what is the Agent Skills layout and trust boundary?

## 2. MCP

- **Current spec: `2026-07-28`.** The protocol is **stateless**: no `initialize` handshake and no
  `Mcp-Session-Id`. Every request carries `_meta.io.modelcontextprotocol/protocolVersion`,
  `clientInfo`, and `clientCapabilities`. Servers must not initiate JSON-RPC requests. Capabilities
  are discovered through optional `server/discover`; subscriptions moved to `subscriptions/listen`;
  `resources/subscribe`, sampling, roots, and logging are deprecated (SEP-2577). Backward
  compatibility with initialize-era peers is defined by the versioning document.
- **Transports.** stdio = newline-delimited UTF-8 JSON-RPC over a client-launched subprocess.
  Streamable HTTP = one endpoint, POST per message, reply as JSON or a request-scoped SSE stream.
  Cancellation: stdio sends `notifications/cancelled`; HTTP closes the response stream.
- **Tools.** `tools/list` paginates with `cursor`/`nextCursor`, returns `ttlMs`/`cacheScope` for
  caching; deterministic ordering is SHOULD. `tools/call` may return `InputRequiredResult`
  (`resultType: "input_required"`) for multi-round-trip, retried under a new JSON-RPC id.
  Structured output uses `outputSchema` (any JSON Schema type) + `structuredContent`. Protocol errors
  are JSON-RPC errors; tool execution errors use `isError: true` and SHOULD be fed back to the model.
  **No numeric output-size cap is specified**; clients must implement their own timeout and
  validation.
- **Security.** Clients MUST treat tool annotations as untrusted unless they come from trusted
  servers. Humans-in-the-loop SHOULD always be able to deny. Servers MUST validate inputs, rate-limit,
  and sanitize output.
- **Rust SDK: `rmcp` 3.12.0** (2026-11-26), Apache-2.0, MSRV 1.88, edition 2024. Implements
  `2026-07-28` and `2025-11-25` with `ClientLifecycleMode::{Initialize, Discover, Auto}`; transports:
  child process, streamable HTTP client, io; subscriptions, MRTR, tasks, request-state codec,
  skills-fs. Maturity: three major versions in ~20 months; fast-moving but production-usable.

## 3. ACP

- **v1 is stable** (`protocolVersion: 1`, MAJOR-only); **v2 is Preview**.
- Flow: `initialize` → `session/new` or `session/load` → `session/prompt` → `session/update`
  notifications → `session/cancel`. Agent baseline: `initialize`, `authenticate`, `session/new`,
  `session/prompt`; client baseline: `session/request_permission`.
- Permission options: `kind` in `{allow_once, allow_always, reject_once, reject_always}`; outcome
  `selected{optionId}` or `cancelled`. **The agent owns remembered decisions**; `kind` is a UI hint
  and automatic approval must not rely on `title`.
- Cancellation: optional `$/cancel_request` or feature-specific `session/cancel`; implementations
  MUST answer with a valid `cancelled` result or error `-32800`.
- Rust crate: `agent-client-protocol` (SDK 1.0, powers Zed). License and MSRV still **verify**.

## 4. Agent Skills

- A directory with required `SKILL.md`; frontmatter requires `name` (1-64, `a-z0-9-`, must match the
  parent directory) and `description` (1-1024); optional `license`, `compatibility` (<=500),
  `metadata`, and experimental `allowed-tools`. Optional `scripts/`, `references/`, `assets/`.
- Three-tier progressive disclosure: catalog (~50-100 tokens), body (<5000 tokens / <500 lines),
  resources on demand.
- **Trust boundary:** project-level skills come from the repository being worked on and may be
  untrusted. Gate project-level loading behind a trust check; allowlist skill directories so bundled
  resources do not trigger prompts. `allowed-tools` is advisory, not enforcement.

## 5. Local implementation audit (`crates/axion-core/src/mcp.rs`)

| Finding | Impact |
| --- | --- |
| Declares `2025-03-26` | Five revisions behind; stateless peers will reject |
| Never sends `notifications/initialized` | Invalid even for the declared old revision |
| No `_meta` protocolVersion/clientInfo/capabilities | Cannot speak `2026-07-28` |
| HTTP: no `Accept: application/json, text/event-stream`, no session/protocol headers, cannot parse SSE | Streamable HTTP broken |
| `read_line` assumes the next line is the reply | Notifications/progress desynchronize responses; **no request/response correlation** |
| No pagination, `outputSchema`, `structuredContent`, or `isError` | Tool results are lossy |
| No cancellation or timeout | A hung server can hang the turn forever |
| Trusts `readOnlyHint` | Violates the spec's MUST-NOT-trust rule |
| `stderr(Stdio::null())` | Server diagnostics discarded |
| `Drop` calls `start_kill()` without waiting | Zombie-process risk |

Good existing choices: strict `mcp::<server>::<tool>` namespacing, `PermissionTier` gating before
`tools/call`, and crash-to-`AXION_ERR_MCP_TRANSPORT` mapping.

## 6. Recommendation

- **Adopt `rmcp` 3.12** for the MCP client instead of the hand-written JSON-RPC loop; keep namespacing
  and permission-tier gating as host policy above the SDK.
- Target `2026-07-28` with `ClientLifecycleMode::Auto` for 2025-11-25 legacy peers.
- **Adopt ACP v1** via `agent-client-protocol`; reject v2 Preview until stable.
- **Adopt Agent Skills** with mandatory project-trust gating and directory allowlisting; treat
  `allowed-tools` as advisory and enforce real permissions in AXION.
- Replace `crates/axion-core/src/mcp.rs` in M3 (tracked under feature 007) instead of patching the hand-rolled JSON-RPC loop.

## 7. Risks and open questions

- Exact `ToolAnnotations` field set on the 2026-07-28 tools page is not enumerated; confirm in
  `schema/2026-07-28/schema.ts` before mapping to `PermissionTier`.
- No spec-level output-size cap; AXION must define its own.
- ACP crate license, MSRV, and v2 Preview breakage are unverified.
- `rmcp` is fast-moving; pin the version and track migration guides.

## 8. References

- MCP specification: https://modelcontextprotocol.io/specification/latest and
  https://modelcontextprotocol.io/specification/2026-07-28/{architecture,basic/transports,server/tools}.md
- MCP repository: https://github.com/modelcontextprotocol/modelcontextprotocol
- rmcp: https://github.com/modelcontextprotocol/rust-sdk and https://crates.io/crates/rmcp
- ACP: https://agentclientprotocol.com/ (v1 overview, tool-calls, cancellation) and
  https://agentclientprotocol.com/libraries/rust.md
- Agent Skills: https://agentskills.io/specification and
  https://agentskills.io/client-implementation/adding-skills-support.md
- Local: `crates/axion-core/src/mcp.rs`, `tests/mcp_client.rs`.

## 9. Acceptance bar

Complete when the replacement client passes contract tests against both 2025-11-25 and 2026-07-28
fixtures, cancellation/timeout tests, and a malicious-server isolation test. Protocol facts here are
covered; implementation is M3 work.
