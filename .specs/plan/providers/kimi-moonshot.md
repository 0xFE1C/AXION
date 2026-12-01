# Provider Playbook — Kimi / Moonshot AI

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented; no live login) · Release: supported, not release-blocking in v1

## 1. Products and accounts

- Moonshot API (global `https://api.moonshot.ai`, China `https://api.moonshot.cn`); pay-as-you-go, no subscription plan.
- Kimi Code CLI/ACP (separate product; `kimi login`, `kimi acp`, `kimi -p`).
- Kimi web subscription (web surface undocumented for third-party automation).

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Official OAuth/device | `official (first-party only)` | Run the Kimi Code `kimi login` device flow; no third-party client registration is documented. | `~/.kimi-code/` (exact token file not documented) | RFC 8628 device-code | Device flow completes; `kimi doctor` passes. | L2/L3 |
| L1 | Local credential reuse | `partial` | Read `~/.kimi-code/` read-only if the token file is identified; otherwise use manual capture. | `~/.kimi-code/` (copy only) | Kimi Code store | Source CLI still works after copy. | L2/L3 |
| L2 | Manual API key | `official` | Create a key at the platform console; store it in the keychain; select a model. | OS keychain | Chat: `https://api.moonshot.ai/v1/chat/completions`; Responses: `/v1/responses`; Messages: `/anthropic/v1/messages` | A streamed turn; usage recorded; errors mapped. | L3 |
| L3 | Provider binary | `tolerated (documented)` | Use `kimi acp` (ACP v1 over stdio JSON-RPC), `kimi -p --output-format stream-json`, or `kimi web` local REST/WS. | Kimi Code login state | ACP v1 stdio; local REST/WS bearer at `~/.kimi-code/server.token` | `kimi --version`, `kimi doctor`, ACP initialize. | L2 |
| L4 | Own OAuth client | `unknown` | No public client registration documented; verify before use. | - | - | - | L2/L3 |
| L5 | Fingerprint matching | `n/a` | Unapproved; do not present. | - | - | - | L2/L3 |
| L6 | Local shim over web | `unknown/unofficial` | kimi.com web is undocumented; ToS 3.4(9) restricts extraction outside APIs. Expose only with disclosure. | Keychain cookie jar | kimi.com | Fixture replay; challenge solve. | L7 |
| L7 | Browser transport | `unknown/unofficial` | Drive the logged-in web UI in the isolated profile; disclose ToS risk. | Browser profile | kimi.com | A turn streams; takeover works. | Manual capture |

### Wire facts

- Chat Completions SSE ends with `data: [DONE]`; Anthropic Messages ends with `message_stop` and sends no `[DONE]`.
- Anthropic calls require `anthropic-version: 2023-06-01` plus `Authorization: Bearer`.
- Models: `kimi-k3.1-pro`, `kimi-k3.1-pro-highspeed`, `kimi-k3` (1M context). Deprecated: `kimi-k2.7-code`, `kimi-k2.6`, `kimi-k2.5`, `moonshot-v1-*`.
- Errors: `rate_limit_reached_error`, `engine_overloaded_error`, `exceeded_current_quota_error`; 504 after 900 s idle (stream to avoid).
- China and global keys are not interchangeable (401 on mismatch).

## 3. Diagnostics checklist

- Key type and region (`.ai` vs `.cn`)
- Model availability
- Quota and rate-limit tier
- SSE terminator per protocol
- Kimi Code CLI version and ACP handshake
- Bot challenge (web paths)

## 4. Disclosure and ToS

- The API platform is pay-as-you-go; Kimi Code is a separate subscription product.
- Web extraction is unverified and restricted by ToS 3.4(9); expose it only as an unofficial level with disclosure.
- Credentials are never shared or pooled.

## 5. Fixtures and tests

- Chat Completions stream fixture (`[DONE]`)
- Anthropic Messages fixture (no `[DONE]`)
- Responses fixture
- ACP initialize fixture (`kimi acp`)

## 6. Open unknowns

- Kimi Code OAuth token filename/format inside `~/.kimi-code/`
- Whether the device flow accepts a third-party `client_id`
- kimi.com cookie/CSRF requirements
- Exact tier rate limits

## 7. Sources (accessed 2026-12-01)

- https://platform.kimi.ai/docs/api/overview
- https://platform.kimi.ai/docs/api/messages
- https://platform.kimi.ai/docs/api/errors
- https://platform.kimi.ai/docs/pricing/limits
- https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-command.html
- https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp.html
- https://platform.kimi.ai/docs/agreement/modeluse.md

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
