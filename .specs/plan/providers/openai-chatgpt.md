# Provider Playbook — OpenAI / ChatGPT

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented by OmniRoute@cc595e5; not live-tested by AXION) · Release: release-blocking v1
> **Owner decision CR-002 (2026-12-01):** cookie, localStorage-token, and storageState capture are excluded (A-049). L6 and L7 are not shipped in v1.


## 1. Products and accounts

- ChatGPT subscription (web).
- OpenAI API: Chat Completions and Responses.
- Codex CLI / App Server.
- ChatGPT Web (Codex) browser bridge.

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Official OAuth (SIWC) | `official (documented)` | Dynamic client registration (`dynamic_agent_client`, per-host host id); PKCE S256; loopback 127.0.0.1; persist the returned `oaiapp_` client id. | Keychain | `https://auth.openai.com/api/accounts/authorize`; resource `https://api.openai.com/v1` | SIWC fixture; streamed Responses turn with `store:false`. | L2 |
| L1 | Local credential reuse | `unofficial (documented)` | Read `~/.codex/auth.json` read-only; refresh; never write back. | `~/.codex/auth.json` (copy only) | Codex CLI store | Source CLI still works. | L2/L3 |
| L2 | Manual API key | `official` | Create a dashboard key; store in keychain. | OS keychain | `https://api.openai.com/v1` | Models list + streamed turn. | none |
| L3 | Codex binary as subprocess | `tolerated (documented)` | Codex app-server JSON-RPC/JSONL: initialize, thread/start, turn/start, turn/interrupt, compact. | Codex login state | `learn.chatgpt.com/docs/app-server` | Turn completes; interrupt returns `interrupted`; `-32001` backoff. | L2 |
| L4 | Own OAuth client | `n/a` | Subsumed by SIWC dynamic registration. | - | - | - | L0 |
| L5 | Fingerprint | `fragile` | Apply the versioned header/UA table. | Target credential | Provider headers | Request succeeds; mismatch logged redacted. | L2 |
| L6 | Cookie/localStorage capture | `not supported (A-049)` | Excluded by owner; do not present. | - | - | - | L0/L2/L3 |
| L7 | Browser transport | `not supported (A-049)` | No web transport in v1; use API/OAuth/device/CLI. | - | - | - | L0/L2/L3 |

### How to connect (manual capture)

1. **API key (clean path):** dashboard → create key → paste → test.
2. **SIWC:** start the official sign-in; approve in the browser; AXION stores the issued client id + refresh token.
3. **Codex:** use the installed Codex app-server; no credential copy needed if the CLI is logged in.
4. **Web:** excluded by A-049; do not capture cookies or storageState. Use SIWC/API/Codex.

### Wire facts
- SIWC preview: `store:false`, `stream:true`; rejects `max_output_tokens`, `temperature`, `previous_response_id`, `background`, hosted tools/MCP/file search/code interpreter/computer use.
- Chat Completions remains a compatibility adapter; from GPT-5.4 it cannot use tools with a non-none reasoning effort (AC-004-10).
- Web Codex routes map to fixed backend efforts (`luna`, `think`, `instant`, `medium`, `high`, `extra-high`, `pro`); conflicting explicit effort fails closed.
- ChatGPT rejects true-headless browser shape; runtime turns use headed Chrome.

## 3. Diagnostics checklist
- Token validity/expiry, endpoint/resource, fingerprint version
- Plan/quota and SIWC preview limits
- Browser sign-in, Temporary Chat, tunnel, connector, tool round-trip
- Cloudflare/challenge state (web)

## 4. Disclosure and ToS
- Web levels are excluded (A-049); use SIWC, API key, or Codex.
- StorageState, cookies, runtime keys, and capability tokens never appear in logs/transcripts.
- The legacy `chatgpt-web` providers are retired; do not reintroduce them.

## 5. Fixtures and tests
- SIWC sign-in fixture; Responses stream; Chat Completions compatibility; Codex app-server turn/interrupt; web Temporary Chat + tool round-trip.

## 6. Open unknowns
- SIWC eligibility per plan; quota semantics; exact web DOM selectors; storageState lifetime.

## 7. Sources (accessed 2026-12-01)
- https://developers.openai.com/siwc/token-sharing-open-source/sign-in.md
- https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md
- https://learn.chatgpt.com/docs/app-server.md
- `cheaper-inference/OmniRoute@cc595e5`: `docs/providers/CHATGPT_WEB.md`, `open-sse/executors/chatgpt-web-codex/`, `open-sse/executors/chatgpt-web.ts`

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
