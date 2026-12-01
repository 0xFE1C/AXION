# R03a - Kimi, Z.ai, and Antigravity Connectivity

Status: **Researched (documented; no live login)** · Access date: 2026-12-01
Extends R03. A playbook per provider lives in [plan/providers/](../../plan/providers/README.md).

**Owner decision CR-002 (2026-12-01):** cookie/localStorage/storageState capture is excluded
(A-049); Kimi and Z.ai use API/device/CLI paths only.

## 1. Kimi / Moonshot AI

### Products

- **Moonshot API** at `https://api.moonshot.ai` (global) and `https://api.moonshot.cn` (China).
  Pay-as-you-go; the API platform has **no subscription plan**.
- **Kimi Code** (CLI/ACP) with its own login and data directory; a separate product from the API.
- **Kimi web** subscription; its web surface is undocumented for third-party automation.

### L0-L7

| Level | Status | Evidence | Notes |
| --- | --- | --- | --- |
| L0 official OAuth/device | `official (first-party only)` | `kimi login` uses RFC 8628 device-code for Kimi Code OAuth | No third-party client registration documented |
| L1 local credential reuse | `partial` | Data dir `~/.kimi-code/` documented | Exact token file **not documented**; manual capture required |
| L2 manual API key | `official` | API docs | Key created in the platform console; store in keychain |
| L3 provider binary | `tolerated (documented)` | `kimi acp`, `kimi -p`, `kimi web` | ACP v1 over stdio JSON-RPC; stream-json; local REST/WS with bearer at `~/.kimi-code/server.token` |
| L4 own OAuth client | `unknown` | No public client registration | Verify before use |
| L5 fingerprint | `n/a` | Unapproved | Do not present |
| L6 shim over web | `unknown/unofficial` | kimi.com web undocumented; ToS 3.4(9) restricts extraction outside APIs | Disclosure if exposed; prefer L2/L3 |
| L7 browser transport | `unknown/unofficial` | Same | Slowest; disclosure |

### Wire facts

- OpenAI Chat: `https://api.moonshot.ai/v1/chat/completions` (SSE ends with `data: [DONE]`).
- OpenAI Responses: `https://api.moonshot.ai/v1/responses`.
- Anthropic Messages: `https://api.moonshot.ai/anthropic/v1/messages`; header
  `anthropic-version: 2023-06-01`; stream ends with `message_stop`, **no** `[DONE]`.
- Auth: `Authorization: Bearer $MOONSHOT_API_KEY`.
- Models: `kimi-k3.1-pro`, `kimi-k3.1-pro-highspeed`, `kimi-k3` (1M context). Deprecated:
  `kimi-k2.7-code`, `kimi-k2.6`, `kimi-k2.5`, all `moonshot-v1-*`.
- Errors: `rate_limit_reached_error`, `engine_overloaded_error`, `exceeded_current_quota_error`;
  504 after 900 s idle (use streaming).
- China keys and global keys are not interchangeable (401 on mismatch).

### Verification without credentials

`curl -s -o /dev/null -w '%{http_code}' https://api.moonshot.ai/v1/models` -> 401 with a JSON error
envelope; `https://platform.kimi.ai/docs/openapi.json` for schema validation; assert the SSE
terminator per protocol.

## 2. Z.ai / Zhipu GLM

### Products

- **Standard API**: `https://api.z.ai/api/paas/v4`, `Authorization: Bearer ZAI_API_KEY`.
- **Coding Plan**: Anthropic-compatible `https://api.z.ai/api/anthropic`; OpenAI Chat
  `https://api.z.ai/api/coding/paas/v4`; OpenAI Responses `https://api.z.ai/api/v1`. Claude Code uses
  `ANTHROPIC_AUTH_TOKEN` + `ANTHROPIC_BASE_URL`.
- Keys are separated since 2026-10-16 (Standard / Personal Coding / Team); **key type**, not endpoint,
  determines billing.
- Models: `glm-5.4`, `glm-5.3`, `glm-5.3-flash`, `glm-5.3-flashx`, `glm-5.2`, `glm-5-turbo`;
  Claude Code docs use suffixed ids such as `glm-5.4[1m]`.
- Errors: business codes with HTTP status (1302 rate limit, 1305 overloaded, 1309 plan expired,
  1310 weekly/monthly exhausted, 1311 model not in plan, 1313 fair-use throttle, 1315 wrong key
  type). SSE failures surface in `finish_reason`.

### L0-L7

| Level | Status | Evidence | Notes |
| --- | --- | --- | --- |
| L0 official OAuth/device | `unknown` | No OAuth/device flow documented | Keys only |
| L1 local credential reuse | `not publicly documented` | None | Manual capture required |
| L2 manual API key | `official` | API docs; Coding Plan docs | Standard and Coding Plan keys are separate |
| L3 provider binary | `unknown` | ZCode is a GUI ADE; no CLI/ACP/headless documented | Do not claim a CLI path |
| L4 own OAuth client | `unknown` | None | - |
| L5 fingerprint | `n/a` | - | - |
| L6 shim over web | `unofficial (ToS-prohibited)` | ToS forbids automated access and unauthorized third-party software; Coding Plan is limited to supported tools | **Owner decision 2026-12-01:** expose only as an owner-enabled unofficial level, disclosure + ban-risk warning, default off; API is the clean path |
| L7 browser transport | `unofficial (ToS-prohibited)` | Same | Same; owner-enabled only |

### Verification without credentials

`curl -s https://api.z.ai/api/anthropic/v1/messages` returns a JSON business-code envelope
(`1000`/`1001`) that confirms the error shape; `https://docs.z.ai/openapi.json` for schema validation.

## 3. Google Antigravity

- `agy acp` starts an **ACP v1** server over stdio and identifies as "Antigravity ACP Server";
  an auth failure returns `Authentication required` (`-32000`) with methods `oauth-personal`,
  Gemini Enterprise, ADC.
- Headless: `agy -p`, `--output-format text|json|stream-json` (JSON envelope with `conversation_id`,
  `status`, `usage`).
- Config: `~/.gemini/antigravity-cli/settings.json`, `~/.gemini/config/config.json`,
  `~/.jetbrains/acp.json`; `GOOGLE_GEMINI_BASE_URL` override.
- **ToS:** wrapping Antigravity with a third-party UI via ACP, calling it as a tool/subagent, and
  headless mode are expressly permitted. Extracting OAuth tokens/entitlements for direct use in
  third-party software is **prohibited**. AXION ships **L3 only**, never L1/L2 token extraction.

## 4. Credential locations

| Product | Documented location | Status |
| --- | --- | --- |
| Kimi API key | Platform console; OS storage unspecified | Manual capture |
| Kimi Code OAuth | `~/.kimi-code/`; exact file not documented | Partial; manual capture |
| Z.ai keys | `z.ai/manage-apikey/apikey-list`; no local path | Manual capture |
| Antigravity | OS keyring; entry name not documented | Manual capture; ACP-only use |

## 5. ToS / region risks

- **Z.ai**: Coding Plan is restricted to supported tools; automated access and third-party software
  are prohibited. The web levels must be shown as prohibited, not merely fragile.
- **Antigravity**: ACP/headless allowed; token extraction prohibited. No L1/L2 token reuse.
- **Kimi**: API pay-as-you-go; Kimi Code separate; web extraction unverified and ToS-risky.
- Region: `.ai` vs `.cn` keys are not interchangeable; Z.ai international and `bigmodel.cn` are
  separate consoles.

## 6. Open unknowns

1. Kimi Code OAuth token filename/format inside `~/.kimi-code/`.
2. Whether the Kimi device flow accepts any third-party `client_id` (assumed no).
3. kimi.com cookie/CSRF requirements.
4. Z.ai rate-limit tier numbers.
5. `open.bigmodel.cn/api/paas/v4` base URL on the China host.
6. Whether ZCode has a hidden headless/ACP mode.
7. Antigravity keyring entry naming and token lifetime.

## 7. References (accessed 2026-12-01)

- Kimi API: https://platform.kimi.ai/docs/api/overview, /docs/models, /docs/api/messages,
  /docs/api/errors, /docs/pricing/limits, /docs/guide/kimi-code-cli.md, /docs/agreement/modeluse.md
- Kimi Code CLI/ACP: https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-command.html,
  /reference/kimi-acp.html, /guides/other-agents.html
- Z.ai: https://docs.z.ai/api-reference/introduction.md, /api-reference/api-code.md,
  /devpack/tool/others.md, /devpack/tool/claude.md, /devpack/tool/zcode.md,
  /devpack/usage-policy.md, /devpack/notice/api-key-management.md, /legal-agreement/terms-of-use.md
- Antigravity: https://antigravity.google/docs/cli/acp/, /docs/cli/headless/, /docs/install/,
  https://antigravity.google/terms
