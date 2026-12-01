# Provider Playbook — Kimi / Moonshot AI

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented by OmniRoute@cc595e5; not live-tested by AXION) · Release: supported, not release-blocking in v1
> **Owner decision CR-002 (2026-12-01):** cookie, localStorage-token, and storageState capture are excluded (A-049). L6 and L7 are removed permanently (ADR-0026).


## 1. Products and accounts

- Moonshot API (global `https://api.moonshot.ai`, China `https://api.moonshot.cn`); pay-as-you-go.
- Kimi Code CLI/ACP (separate subscription product; device flow, `kimi acp`, `kimi -p`).
- Kimi web subscription (`www.kimi.ai`); Connect-RPC surface.

## 2. L0-L5 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Official device flow (Kimi Code) | `official (public client id)` | Start the Kimi Code device flow at auth.kimi.com with the public `kimi_id` client; persist access+refresh tokens. | Keychain | `https://auth.kimi.com/api/oauth/device_authorization`; token/refresh `/api/oauth/token` | Device flow completes; a coding turn streams. | L2/L3 |
| L1 | Local credential reuse | `partial` | Read `~/.kimi-code/` read-only if the token file is identified; exact filename is not documented. | `~/.kimi-code/` (copy only) | Kimi Code store | Source CLI still works. | L2/L3 |
| L2 | Moonshot API key | `official` | Create a key at the platform console; store in keychain; select a model. | OS keychain | Chat `/v1/chat/completions`; Responses `/v1/responses`; Messages `/anthropic/v1/messages` | Stream + usage; error taxonomy. | L3 |
| L3 | Kimi Code CLI/ACP | `tolerated (documented)` | Use `kimi acp` (ACP v1 stdio), `kimi -p --output-format stream-json`, or the coding API at `https://api.kimi.com/coding/v1` (OpenAI Chat, Anthropic Messages). | Kimi Code OAuth tokens | ACP v1 stdio; `api.kimi.com/coding/v1` | `kimi doctor`; ACP initialize; `X-Msh-*` identity accepted. | L2 |
| L4 | Own OAuth client | `unknown` | No public third-party client registration beyond the Kimi Code public client; verify. | - | - | - | L2/L3 |
| L5 | Fingerprint matching | `n/a` | Do not present. | - | - | - | L2/L3 |

### How to connect (manual capture)

1. **API (clean path):** platform console → create key → paste into the keychain-backed form → test.
2. **Kimi Code (device flow):** start `kimi login` or the device authorization; approve in the browser; AXION stores access+refresh tokens; select `k3`/`k3.1-pro`.
3. **Web:** excluded by A-049; do not capture cookies or localStorage tokens.

### Wire facts

- Coding API uses `X-Msh-Platform`, `X-Msh-Version`, `X-Msh-Device-Name`, `X-Msh-Device-Model`, `X-Msh-Os-Version`, `X-Msh-Device-Id`, UA `kimi-code-cli/<version>`.
- Chat Completions SSE ends with `[DONE]`; Anthropic Messages ends with `message_stop` (no `[DONE]`).
- Models: `kimi-k3.1-pro`, `kimi-k3.1-pro-highspeed`, `kimi-k3` (1M context). China/global keys are separate.

## 3. Diagnostics checklist
- Key/token type and region (`.ai` vs `.cn` vs `.kimi.com`)
- Model and quota
- SSE terminator per protocol
- Kimi Code device flow / token refresh

## 4. Disclosure and ToS
- Kimi API is pay-as-you-go; Kimi Code is a separate subscription.
- Web extraction and cookie/JWT capture are permanently excluded (A-049 / ADR-0026); use the Moonshot API (L2) or Kimi Code device flow / CLI / ACP (L0/L3).

## 5. Fixtures and tests
- Moonshot Chat/Responses/Messages fixtures (`tests/fixtures/providers/kimi_moonshot_chat.sse`)
- Coding API OpenAI/Anthropic fixtures
- Device-flow fixture

## 6. Open unknowns
- Kimi Code OAuth token filename inside `~/.kimi-code/`.
- Whether other third-party client ids are accepted.

## 7. Sources (accessed 2026-12-01)
- https://platform.kimi.ai/docs/api/overview
- https://platform.kimi.ai/docs/api/messages
- https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-command.html
- https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp.html
- `cheaper-inference/OmniRoute@cc595e5`: `open-sse/config/providers/registry/kimi/{web,coding}/`, `open-sse/executors/kimi-web.ts`, `src/lib/providers/webCookieAuth.ts`

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
