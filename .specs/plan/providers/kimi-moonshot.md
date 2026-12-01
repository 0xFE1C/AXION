# Provider Playbook — Kimi / Moonshot AI

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented by OmniRoute@cc595e5; not live-tested by AXION) · Release: supported, not release-blocking in v1
> **Owner decision CR-002 (2026-12-01):** cookie, localStorage-token, and storageState capture are excluded (A-049). L6 and L7 are not shipped in v1.


## 1. Products and accounts

- Moonshot API (global `https://api.moonshot.ai`, China `https://api.moonshot.cn`); pay-as-you-go.
- Kimi Code CLI/ACP (separate subscription product; device flow, `kimi acp`, `kimi -p`).
- Kimi web subscription (`www.kimi.ai`); Connect-RPC surface.

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Official device flow (Kimi Code) | `official (public client id)` | Start the Kimi Code device flow at auth.kimi.com with the public `kimi_id` client; persist access+refresh tokens. | Keychain | `https://auth.kimi.com/api/oauth/device_authorization`; token/refresh `/api/oauth/token` | Device flow completes; a coding turn streams. | L2/L3 |
| L1 | Local credential reuse | `partial` | Read `~/.kimi-code/` read-only if the token file is identified; exact filename is not documented. | `~/.kimi-code/` (copy only) | Kimi Code store | Source CLI still works. | L2/L3 |
| L2 | Moonshot API key | `official` | Create a key at the platform console; store in keychain; select a model. | OS keychain | Chat `/v1/chat/completions`; Responses `/v1/responses`; Messages `/anthropic/v1/messages` | Stream + usage; error taxonomy. | L3 |
| L3 | Kimi Code CLI/ACP | `tolerated (documented)` | Use `kimi acp` (ACP v1 stdio), `kimi -p --output-format stream-json`, or the coding API at `https://api.kimi.com/coding/v1` (OpenAI Chat, Anthropic Messages). | Kimi Code OAuth tokens | ACP v1 stdio; `api.kimi.com/coding/v1` | `kimi doctor`; ACP initialize; `X-Msh-*` identity accepted. | L2 |
| L4 | Own OAuth client | `unknown` | No public third-party client registration beyond the Kimi Code public client; verify. | - | - | - | L2/L3 |
| L5 | Fingerprint matching | `n/a` | Do not present. | - | - | - | L2/L3 |
| L6 | Cookie/localStorage capture | `not supported (A-049)` | Excluded by owner; do not present. | - | - | - | L0/L2/L3 |
| L7 | Browser transport | `not supported (A-049)` | No web transport in v1; use API/OAuth/device/CLI. | - | - | - | L0/L2/L3 |

### How to connect (manual capture)

1. **API (clean path):** platform console → create key → paste into the keychain-backed form → test.
2. **Kimi Code (device flow):** start `kimi login` or the device authorization; approve in the browser; AXION stores access+refresh tokens; select `k3`/`k3.1-pro`.
3. **Web:** excluded by A-049; do not capture cookies or localStorage tokens.

### Wire facts

- Web Connect-RPC body uses `scenario: SCENARIO_K2D5`, `thinking: true`, `enable_plugin: false`; models `k3`/`k2d6`; OpenAI function tools are rejected.
- Coding API uses `X-Msh-Platform`, `X-Msh-Version`, `X-Msh-Device-Name`, `X-Msh-Device-Model`, `X-Msh-Os-Version`, `X-Msh-Device-Id`, UA `kimi-code-cli/<version>`.
- Chat Completions SSE ends with `[DONE]`; Anthropic Messages ends with `message_stop` (no `[DONE]`).
- Models: `kimi-k3.1-pro`, `kimi-k3.1-pro-highspeed`, `kimi-k3` (1M context). China/global keys are separate.

## 3. Diagnostics checklist
- Key/token type and region (`.ai` vs `.cn` vs `.kimi.com`)
- Model and quota
- SSE terminator per protocol
- Kimi Code device flow / token refresh
- Web token expiry and challenge

## 4. Disclosure and ToS
- Kimi API is pay-as-you-go; Kimi Code is a separate subscription.
- Web extraction is excluded (A-049); use the Moonshot API or Kimi Code device flow.

## 5. Fixtures and tests
- Moonshot Chat/Responses/Messages fixtures
- Coding API OpenAI/Anthropic fixtures
- Device-flow fixture
- Kimi web Connect-RPC fixture (unofficial)

## 6. Open unknowns
- Kimi web token refresh/expiry behavior.
- Kimi Code OAuth token filename inside `~/.kimi-code/`.
- Whether other third-party client ids are accepted.
- Exact web selectors for browser transport.

## 7. Sources (accessed 2026-12-01)
- https://platform.kimi.ai/docs/api/overview
- https://platform.kimi.ai/docs/api/messages
- https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-command.html
- https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp.html
- `cheaper-inference/OmniRoute@cc595e5`: `open-sse/config/providers/registry/kimi/{web,coding}/`, `open-sse/executors/kimi-web.ts`, `src/lib/providers/webCookieAuth.ts`

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
