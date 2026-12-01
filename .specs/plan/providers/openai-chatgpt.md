# Provider Playbook — OpenAI / ChatGPT

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented by OmniRoute@cc595e5; not live-tested by AXION) · Release: release-blocking v1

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
| L6 | Shim over chatgpt.com | `unofficial (third-party reference)` | Paste the **full Cookie request header** from a live signed-in request; run the browser-backed Temporary Chat check; replace the raw cookie with the verified Playwright **storageState** + runtime key. Headed Chrome is required; use Xvfb or the Docker sidecar with an internal CDP proxy. Tool turns need `tunnel-client` + a custom connector. | Keychain (storageState + runtime key); isolated browser profile | `https://chatgpt.com`; Playwright + CDP | Temporary Chat check passes; a text turn streams; a tool turn round-trips with the connector. | L7 |
| L7 | Browser transport | `unofficial` | Drive the signed-in ChatGPT UI in the isolated headed browser; extract the answer from the page. | Browser profile | chatgpt.com | A turn streams; takeover works. | Manual API key |

### How to connect (manual capture)

1. **API key (clean path):** dashboard → create key → paste → test.
2. **SIWC:** start the official sign-in; approve in the browser; AXION stores the issued client id + refresh token.
3. **Codex:** use the installed Codex app-server; no credential copy needed if the CLI is logged in.
4. **Web (unofficial):** sign in at `chatgpt.com` → DevTools → Network → open a chat request → copy the full `Cookie` request header → paste → run the browser check → store the resulting storageState. On expiry, re-capture. Do **not** use the retired `chatgpt-web` provider (410 `PROVIDER_RETIRED`).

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
- Non-official web levels reuse a subscription session; quota sharing and account restriction risk.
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
