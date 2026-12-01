# Provider Playbook — Z.ai / Zhipu GLM

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented by OmniRoute@cc595e5; not live-tested by AXION) · Release: supported, not release-blocking; web unofficial, default off

## 1. Products and accounts

- Standard API: `https://api.z.ai/api/paas/v4`.
- Coding Plan: Anthropic `https://api.z.ai/api/anthropic`, OpenAI Chat `https://api.z.ai/api/coding/paas/v4`, Responses `https://api.z.ai/api/v1`.
- Z.ai web (`chat.z.ai`); ZCode GUI.
- Keys separated since 2026-10-16: Standard / Personal Coding / Team; key type determines billing.

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | OAuth/device | `unknown` | No documented flow; keys only. | - | - | - | L2 |
| L1 | Local credential reuse | `not publicly documented` | Manual capture only. | - | - | - | L2 |
| L2 | API key | `official` | Create a Standard or Coding Plan key; store in keychain; select a model. | OS keychain | Standard `/api/paas/v4`; Coding Plan `/api/anthropic`, `/api/coding/paas/v4`, `/api/v1` | Stream per protocol; key-type errors mapped. | none |
| L3 | Provider binary | `unknown` | ZCode is a GUI ADE; no CLI/ACP documented. | - | - | - | L2 |
| L4 | Own OAuth client | `unknown` | None documented. | - | - | - | L2 |
| L5 | Fingerprint | `n/a` | Do not present. | - | - | - | L2 |
| L6 | Shim over chat.z.ai | `unofficial (ToS-prohibited; default off)` | Sign in at `chat.z.ai`; copy the `token` JWT from localStorage; send Bearer + userId; create chat + completion; handle captcha. | Keychain (JWT) | `https://chat.z.ai`; Bearer JWT | A test turn streams; no caller tools. | L7 |
| L7 | Browser transport | `unofficial (ToS-prohibited; default off)` | Drive the signed-in UI with the same localStorage token. | Browser profile | chat.z.ai | A turn streams; takeover works. | Manual API key |

### How to connect (manual capture)

1. **API (clean path):** console → create Standard or Coding Plan key → paste into keychain → test.
2. **Web (owner-enabled unofficial):** sign in at `chat.z.ai` → DevTools → Application → Local Storage → copy `token` → acknowledge disclosure and ban risk → paste → test.
   The token is a JWT; AXION derives/checks the userId from the payload. Do not paste a raw cookie as a token.
3. **Claude Code-compatible Coding Plan:** set `ANTHROPIC_AUTH_TOKEN` and `ANTHROPIC_BASE_URL=https://api.z.ai/api/anthropic` in the managed process, not in logs.

### Wire facts
- Auth: `Authorization: Bearer ZAI_API_KEY`; Claude Code uses `ANTHROPIC_AUTH_TOKEN` + `ANTHROPIC_BASE_URL`.
- Models: `glm-5.4`, `glm-5.3`, `glm-5.3-flash`, `glm-5.3-flashx`, `glm-5.2`, `glm-5-turbo`; suffixed `[1m]` ids in Claude Code docs.
- Errors: 1302 rate limit, 1305 overloaded, 1309 plan expired, 1310 weekly/monthly exhausted, 1311 model not in plan, 1313 fair-use, 1315 wrong key type; SSE failures in `finish_reason`.
- Web: JWT userId required; `captchaVerifyParam` supported; frontend version probed from the homepage; caller tools disabled.

## 3. Diagnostics checklist
- Key type (Standard/Coding/Team), plan expiry, quota
- Model included in the plan
- Region/console
- Web JWT expiry and captcha
- Error business code / `finish_reason`

## 4. Disclosure and ToS
- Coding Plan is restricted to officially supported tools; automated access and unauthorized third-party software are prohibited.
- The default path is the API key. Web levels are owner-enabled only, with disclosure and a ban-risk warning (A-044/A-047).

## 5. Fixtures and tests
- Standard API stream; Anthropic Messages; OpenAI Responses; key-type error; web JWT (unofficial)

## 6. Open unknowns
- Rate-limit tiers; `open.bigmodel.cn/api/paas/v4` base URL; ZCode headless mode; captcha requirements.

## 7. Sources (accessed 2026-12-01)
- https://docs.z.ai/api-reference/introduction.md
- https://docs.z.ai/devpack/tool/others.md
- https://docs.z.ai/devpack/tool/claude.md
- https://docs.z.ai/legal-agreement/terms-of-use.md
- `cheaper-inference/OmniRoute@cc595e5`: `open-sse/config/providers/registry/zai-web/`, `open-sse/executors/zai-web.ts`

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
