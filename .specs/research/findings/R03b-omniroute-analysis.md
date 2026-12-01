# R03b - OmniRoute Account-Connection Analysis

Status: **Reference analysis** - behavior read from a third-party repository; no code was executed,
no install was run, and nothing here is live-verified by AXION.
Reference: `cheaper-inference/OmniRoute` @ `cc595e50e1186e5024cd33fe43d7a7ef8b4375dd`, MIT,
cloned read-only into `.references/cheaper-inference__OmniRoute`. Access date: 2026-12-01.

**Owner decision CR-002 (2026-12-01):** cookie, localStorage-token, and storageState capture are
excluded from AXION support (A-049). OmniRoute behavior is recorded as reference only; the supported
paths are API key, OAuth/device, CLI/ACP, and setup-token.

Method: shallow clone, source/docs read only. This finding describes **behavior**, not copied code.
Everything below cites a file path at the pinned commit.

## 1. Architecture pattern

- A provider registry declares `authType` (`apikey` or `oauth`), `authHeader`, `baseUrl`, model
  catalog, and an `oauth` block (`authUrl`, `tokenUrl`, `refreshUrl`, `clientIdEnv`,
  `clientIdDefault`) — e.g. `open-sse/config/providers/registry/kimi/coding/index.ts`.
- Each provider has an executor that builds the upstream request and maps the stream
  (`open-sse/executors/<provider>.ts`). Web-cookie providers are executors, not API-key aliases.
- Connections are rows in SQLite `provider_connections` with `access_token`, `refresh_token`,
  `token_expires_at`, `api_key`, `id_token`, `auth_type`, `priority`, `is_active`, `proxy_enabled`;
  credentials are encrypted at rest with AES-256-GCM (`bin/cli/provider-store.mjs`).
- Resilience is layered: provider circuit breaker, per-connection cooldown, and per-model lockout
  (`open-sse/services/accountFallback.ts`). Terminal states `banned`, `expired`,
  `credits_exhausted` are not plain cooldowns.
- OAuth CLI supports device flow (Copilot) and authorization-code PKCE (Codex, via callback server +
  poll); `slow_down` is handled per RFC 8628 (`bin/cli/commands/oauth.mjs`).

## 2. Kimi / Moonshot

### Kimi web (`kimi-web`)

- Base `https://www.kimi.ai`; request is **Connect-RPC**, not plain REST:
  `Content-Type: application/connect+json`, `connect-protocol-version: 1`,
  `Authorization: Bearer <access_token>` (`open-sse/executors/kimi-web.ts`).
- The access token comes from the signed-in SPA's **localStorage** `access_token`; legacy cookie
  `kimi-auth` is also accepted. The executor extracts it with `extractKimiAccessToken`
  (`src/lib/providers/webCookieAuth.ts`), and rejects browser cookies if no token is found.
- Models `k3`/`k2d6` use `scenario: SCENARIO_K2D5`, `thinking: true`, `enable_plugin: false`;
  caller-supplied OpenAI function tools are rejected. Cookie is not replayed; only the token is
  forwarded (`open-sse/executors/kimi-web.ts`).
- Practical connect flow: sign in at `www.kimi.ai`, open DevTools, capture `access_token` from
  localStorage (or the `kimi-auth` cookie), paste it as the credential, validate with a test turn.

### Kimi coding (`kimi-coding`)

- **OAuth device flow** with a public client id resolved via `resolvePublicCred("kimi_id")`;
  `authUrl=https://auth.kimi.com/api/oauth/device_authorization`,
  `tokenUrl/refreshUrl=https://auth.kimi.com/api/oauth/token`
  (`open-sse/config/providers/registry/kimi/coding/index.ts`).
- Base `https://api.kimi.com/coding/v1`; OpenAI Chat `/chat/completions` and Anthropic Messages
  `/messages?beta=true`; `x-api-key` auth header plus `Anthropic-Version`.
- Identity headers `X-Msh-Platform`, `X-Msh-Version`, `X-Msh-Device-Name`, `X-Msh-Device-Model`,
  `X-Msh-Os-Version`, `X-Msh-Device-Id`; UA `kimi-code-cli/<version>` (pinned 2.1.1, refreshed from
  npm) (`open-sse/config/providers/registry/kimi/coding/runtime.ts`).
- This is the strongest third-party evidence that Kimi subscription connectivity is possible
  without cookie scraping: use the device flow and the CLI identity headers.

## 3. Z.ai / Zhipu GLM

### Z.ai web (`zai-web`)

- Base `https://chat.z.ai`; the session is a **Bearer JWT in localStorage `token`**, not a cookie.
  The executor extracts it with `extractZaiToken`, derives `userId` from the JWT payload, and
  rejects a token without one (`open-sse/executors/zai-web.ts`).
- Requests create a remote chat and then a completion with `requestId`/`timestamp`/`token`/`userId`;
  headers are built by `buildZaiHeaders`; `captchaVerifyParam` is supported; the frontend version is
  probed from the homepage and cached (`open-sse/executors/zai-web.ts`).
- Models `glm-5.3-flash`, `glm-5.3`, `glm-5.2`; caller tools are disabled; a real-UI browser
  fallback types into `chat.z.ai` using the same localStorage token
  (`open-sse/config/providers/registry/zai-web/index.ts`).
- Practical connect flow: sign in at `chat.z.ai`, copy the `token` value from localStorage, paste it,
  validate. This is technically feasible but **ToS-prohibited** for third-party use; AXION exposes it
  only as an owner-enabled unofficial level with disclosure (A-044/A-047).

### Z.ai API

- Standard `https://api.z.ai/api/paas/v4`; Coding Plan Anthropic `/api/anthropic`, OpenAI Chat
  `/api/coding/paas/v4`, Responses `/api/v1`; key type determines billing
  (`open-sse/config/providers/registry/glm/index.ts` and R03a).

## 4. ChatGPT web / Codex

- The Codex web bridge requires a **full Cookie header** from a signed-in ChatGPT session
  (`docs/providers/CHATGPT_WEB.md`).
- After the connection check, the raw cookie is replaced by the verified **Playwright storage
  state** plus a runtime key, stored through the encrypted credential layer; the raw cookie is not
  retained. Session expiry requires a fresh cookie and a re-check.
- Runtime turns use **headed Chrome** (ChatGPT rejects the true-headless browser shape); displayless
  hosts need Xvfb or the Docker sidecar with an internal CDP proxy. Tool turns need
  `tunnel-client` plus a custom connector; a per-turn capability is issued, and Codex alone decides
  approval/execution.
- The legacy `chatgpt-web`/`cgpt-web` providers were retired (410 `PROVIDER_RETIRED`) because their
  provenance could not be cleared. Do not base AXION on them.
- Model routes map to fixed backend efforts (`luna`, `think`, `instant`, `medium`, `high`,
  `extra-high`, `pro`); conflicting explicit effort fails closed.
- Practical connect flow: sign in at `chatgpt.com`, copy the full Cookie request header from a live
  request, paste it, run the browser-backed Temporary Chat check, then store the resulting storage
  state. AXION should store this in the keychain and keep the browser profile isolated.

## 5. Claude web and Claude Code

- Claude Web accepts the full `claude.ai` Cookie header or a bare session value (normalized to
  `sessionKey`). It resolves the organization via `GET https://claude.ai/api/organizations`, then
  posts to `/api/organizations/{orgId}/chat_conversations/{conversationId}/completion` (or
  `retry_completion`) (`docs/providers/CLAUDE_WEB.md`, `open-sse/executors/claude-web.ts`).
- Default transport is a direct TLS fetch with a **Chrome 146 profile**; a Cloudflare 403 challenge
  can fall back to a pooled Playwright context. `cf_clearance` is bound to UA/TLS/JA3/IP, so the
  fingerprint must match the one that solved the challenge (`open-sse/config/claudeWebFingerprint.ts`,
  `open-sse/executors/claude-web/transport.ts`).
- Cookies never leave the browser context for the direct client; the browser adapter keeps them in
  the same Playwright context. SSE is parsed strictly (LF/CRLF, multiline data, `message_stop`,
  16 MiB cap).
- **Claude Code setup token:** run `claude setup-token` on a logged-in machine; it prints a
  `sk-ant-oat01-...` token valid for one year with `user:inference` scope. OmniRoute validates it
  with a `max_tokens: 1` request before storing, has no refresh token, and requires a new token on
  401 (`docs/providers/CLAUDE_CODE_SETUP_TOKEN.md`). This is the best manual-capture path for
  headless Claude Code use.
- Practical connect flow: either (a) paste the full Cookie header from a live `claude.ai` request and
  let the browser solve Cloudflare, or (b) run `claude setup-token` and paste the one-year token.

## 6. Google Antigravity

- OmniRoute talks directly to Google Cloud Code API hosts
  (`daily-cloudcode-pa.googleapis.com`, `cloudcode-pa.googleapis.com`), with OAuth refresh and a
  discovered **projectId**: `loadCodeAssist` -> `onboardUser` -> retry `loadCodeAssist`; then
  `/v1internal:models` and `/v1internal:fetchAvailableModels`
  (`open-sse/config/antigravityUpstream.ts`, `docs/guides/ANTIGRAVITY-ONBOARDING.md`).
- Quota is account-shared (5-hour sprint + 7-day baseline); multiple Google accounts create
  independent pools. Credits/overage are handled separately.
- **AXION does not adopt this direct token path.** Antigravity ToS permits ACP/headless wrapping but
  prohibits extracting OAuth tokens/entitlements for direct third-party use (R03a). The reference is
  useful only to understand projectId/quota; AXION keeps L3 via `agy acp`/`agy -p`.

## 7. What AXION adopts / rejects

**Adopt (behavior, not code):**
- Provider registry shape: auth type, header, base URL, model catalog, OAuth endpoints, executor.
- Per-connection credential records with expiry, priority, and enabled state — but stored in the
  **OS keychain**, not an encrypted SQLite table (Constitution Art. III.4).
- Per-connection cooldown + terminal states (`banned`, `expired`, `credits_exhausted`) and model
  lockout as diagnostics; keep AXION's quota-only rotation (A-030).
- Strict SSE parsers, one-year Claude Code setup-token as L2/L3 manual capture, and Kimi device flow
  + `X-Msh-*` identity.
- Cookie/localStorage/storageState capture, headed-Chrome web sessions, and the Z.ai web JWT are
  **observed but not adopted** (CR-002/A-049).

**Reject:**
- AES-256-GCM credential storage in the app DB (AXION uses keychain only).
- Rotation on any 429 (owner chose hard-quota-only).
- Direct Antigravity token extraction/upstream calls (ToS).
- The retired `chatgpt-web` providers.
- Unbounded caller tools on web surfaces.

## 8. Open unknowns

- Kimi Code OAuth token filename/refresh behavior in `~/.kimi-code/`.
- Z.ai captcha requirements in practice and JWT expiry behavior.
- Claude `cf_clearance` lifetime and browser-pool behavior across OSes.
- ChatGPT storageState/tunnel behavior without a display or Docker sidecar.
- Antigravity projectId edge cases and quota accounting.

## 9. References (access date 2026-12-01)

- `cheaper-inference/OmniRoute` @ `cc595e50e1186e5024cd33fe43d7a7ef8b4375dd`, MIT.
- Files: `open-sse/config/providers/registry/{kimi/web,kimi/coding,zai-web,glm,chatgpt-web-codex,claude/web,antigravity}/`, `open-sse/executors/{kimi-web,zai-web,chatgpt-web,claude-web}.ts`,
  `open-sse/services/accountFallback.ts`, `bin/cli/provider-store.mjs`, `bin/cli/commands/oauth.mjs`.
- Docs: `docs/providers/CHATGPT_WEB.md`, `docs/providers/CLAUDE_WEB.md`,
  `docs/providers/CLAUDE_CODE_SETUP_TOKEN.md`, `docs/guides/ANTIGRAVITY-ONBOARDING.md`,
  `docs/getting-started/WEB-COOKIE-GUIDE.md`.
