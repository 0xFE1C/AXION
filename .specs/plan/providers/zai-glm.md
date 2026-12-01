# Provider Playbook — Z.ai / Zhipu GLM

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented; no live login) · Release: supported, not release-blocking; web unofficial, default off

## 1. Products and accounts

- Standard API: `https://api.z.ai/api/paas/v4`.
- GLM Coding Plan: Anthropic-compatible `https://api.z.ai/api/anthropic`; OpenAI Chat
  `https://api.z.ai/api/coding/paas/v4`; OpenAI Responses `https://api.z.ai/api/v1`.
- Z.ai web subscription (`chat.z.ai`); ZCode is a GUI ADE with no documented CLI/ACP.
- Keys are separated by type since 2026-10-16: Standard, Personal Coding, Team. Key type determines billing.

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Official OAuth/device | `unknown` | No OAuth/device flow documented; keys only. | - | - | - | L2 |
| L1 | Local credential reuse | `not publicly documented` | No documented store; use manual capture. | - | - | - | L2 |
| L2 | Manual API key | `official` | Create a Standard or Coding Plan key in the console; store it in the keychain; select a model. | OS keychain | Standard: `https://api.z.ai/api/paas/v4`; Coding Plan: `/api/anthropic`, `/api/coding/paas/v4`, `/api/v1` | A streamed turn per protocol; key-type errors mapped. | none (API is the clean path) |
| L3 | Provider binary | `unknown` | ZCode is a GUI ADE; no CLI/ACP/headless documented. Do not claim a path. | - | - | - | L2 |
| L4 | Own OAuth client | `unknown` | No public client registration documented. | - | - | - | L2 |
| L5 | Fingerprint matching | `n/a` | Do not present. | - | - | - | L2 |
| L6 | Local shim over web | `unofficial (ToS-prohibited; default off)` | Owner decision 2026-12-01: expose only after an explicit disclosure acknowledgement; label unofficial and warn about ban risk. ToS forbids automated access and unauthorized third-party software; Coding Plan is limited to supported tools. | Keychain cookie jar | chat.z.ai | Fixture replay | L7 (also unofficial, default off) |
| L7 | Browser transport | `unofficial (ToS-prohibited; default off)` | Same disclosure and ban-risk warning; owner-enabled only. | Browser profile | chat.z.ai | A turn streams | Manual API key |

### Wire facts

- Auth: `Authorization: Bearer ZAI_API_KEY`; Claude Code uses `ANTHROPIC_AUTH_TOKEN` + `ANTHROPIC_BASE_URL`.
- Models: `glm-5.4`, `glm-5.3`, `glm-5.3-flash`, `glm-5.3-flashx`, `glm-5.2`, `glm-5-turbo`;
  Claude Code docs use suffixed ids such as `glm-5.4[1m]`.
- Errors: business codes with HTTP status: 1302 rate limit, 1305 overloaded, 1309 plan expired,
  1310 weekly/monthly exhausted, 1311 model not in plan, 1313 fair-use throttle, 1315 wrong key type.
  SSE failures surface in `finish_reason`.
- China counterpart is `docs.bigmodel.cn`; the base URL on that host is not verified in this pass.

## 3. Diagnostics checklist

- Key type (Standard vs Coding Plan vs Team)
- Plan expiry and weekly/monthly quota
- Model included in the plan
- Region and console
- Error business code / `finish_reason`

## 4. Disclosure and ToS

- Coding Plan is restricted to officially supported tools; AXION is not on that list.
- Automated access, scraping, and unauthorized third-party software are prohibited.
- The default supported path is the API key; web levels are marked unofficial and are off by default.
- Enabling a web level requires a plain-language disclosure acknowledgement and a ban-risk warning. The owner decision (2026-12-01) accepts this risk; the API remains the clean path.

## 5. Fixtures and tests

- Standard API stream fixture
- Anthropic Messages fixture (Coding Plan)
- OpenAI Responses fixture
- Key-type error fixture

## 6. Open unknowns

- Rate-limit tier numbers
- `open.bigmodel.cn/api/paas/v4` base URL on the China host
- Whether ZCode has a headless/ACP mode
- Exact Coding Plan supported-tool list

## 7. Sources (accessed 2026-12-01)

- https://docs.z.ai/api-reference/introduction.md
- https://docs.z.ai/api-reference/api-code.md
- https://docs.z.ai/devpack/tool/others.md
- https://docs.z.ai/devpack/tool/claude.md
- https://docs.z.ai/devpack/tool/zcode.md
- https://docs.z.ai/devpack/usage-policy.md
- https://docs.z.ai/devpack/notice/api-key-management.md
- https://docs.z.ai/legal-agreement/terms-of-use.md

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
