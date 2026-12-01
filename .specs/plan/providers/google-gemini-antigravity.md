# Provider Playbook — Google / Gemini / Antigravity

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented; no live login) · Release: release-blocking v1 (Gemini); Antigravity is L3-only
> **Owner decision CR-002 (2026-12-01):** cookie, localStorage-token, and storageState capture are excluded (A-049). L6 and L7 are not shipped in v1.


## 1. Products and accounts

- Gemini API (`generateContent`, OpenAI-compatible endpoints where documented).
- GCP OAuth client (installed app).
- Antigravity CLI/ACP (`agy acp`, `agy -p`) — a separate product from the Gemini API.
- Gemini web (browser path only; consumer CLI login removed).

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Consumer Google OAuth | `n/a (removed 2026-06-18)` | Consumer Gemini CLI/Code Assist login no longer exists; do not present it. | - | - | - | L2/L3 |
| L1 | Local credential reuse | `n/a for Gemini; prohibited for Antigravity` | `~/.gemini/oauth_creds.json` consumer path is obsolete. Antigravity ToS forbids extracting OAuth tokens/entitlements for third-party use. | - | - | - | L2/L3 |
| L2 | Manual API key | `official` (Gemini API) | Create an AI Studio API key; store in keychain; choose a model. This calls the Gemini API, **not** the Antigravity entitlement. | OS keychain | `https://generativelanguage.googleapis.com` | A streamed generateContent turn with a function call and thoughtSignature replay. | L3 |
| L3 | CLI/ACP subprocess | `official (documented)` | Antigravity: run `agy acp` (ACP v1 over stdio) or `agy -p --output-format stream-json`; complete an auth method. Gemini CLI: use an API key. | Antigravity OS keyring (ACP handles auth) | ACP v1 stdio; `agy -p` | `agy --version`; ACP initialize returns `agentInfo.name = "Antigravity ACP Server"`; a turn completes. | L2 |
| L4 | Own OAuth client | `official (Gemini)` | Create a GCP OAuth client (installed app); PKCE; consent screen; scopes per docs. | GCP client id + refresh token in keychain | Google OAuth 2.0 | OAuth fixture completes; refresh works. | L2 |
| L5 | Fingerprint matching | `fragile (Gemini); prohibited (Antigravity)` | Apply versioned headers for Gemini only. Antigravity ToS §6 forbids token extraction and raw-proxy use. | Same credential as the target level | Gemini headers | Request succeeds; mismatch logged. | L2/L3 |
| L6 | Cookie/localStorage capture | `not supported (A-049)` | Excluded by owner; do not present. | - | - | - | L0/L2/L3 |
| L7 | Browser transport | `not supported (A-049)` | No web transport in v1; use API/OAuth/device/CLI. | - | - | - | L0/L2/L3 |

### Antigravity specifics

- Commands: `agy acp` (ACP v1, stdio, agent name "Antigravity ACP Server"); `agy -p` with
  `--output-format text|json|stream-json` (JSON envelope with `conversation_id`, `status`, `usage`).
- Auth methods: `oauth-personal`, Gemini Enterprise, ADC; auth failure returns `-32000`.
- Config: `~/.gemini/antigravity-cli/settings.json`, `~/.gemini/config/config.json`,
  `~/.jetbrains/acp.json`; `GOOGLE_GEMINI_BASE_URL` override.
- **ToS:** wrapping Antigravity with a third-party UI via ACP, calling it as a tool/subagent, and
  headless mode are permitted. Extracting OAuth tokens/entitlements for direct third-party use and
  using it as a raw model proxy are prohibited. AXION ships **L3 only**.

### Reference note (OmniRoute@cc595e5)

- Antigravity IDE and `agy` share the same Google OAuth client, token refresh, and Cloud Code API.
- Every connection needs a **projectId**: `loadCodeAssist` → `onboardUser` → retry `loadCodeAssist`; models come from `/v1internal:models` and `:fetchAvailableModels` on `daily-cloudcode-pa.googleapis.com` / `cloudcode-pa.googleapis.com`.
- Quota is account-shared (5-hour sprint + 7-day baseline); multiple Google accounts create independent pools.
- OmniRoute calls these endpoints directly with an OAuth token. **AXION does not adopt that path**; it uses `agy acp` / `agy -p` only, per the Antigravity ToS (R03a/R03b).

## 3. Diagnostics checklist

- Gemini API key validity and quota
- GCP client consent/scopes
- Antigravity CLI version and ACP handshake
- Auth method availability (oauth-personal/Enterprise/ADC)
- Provider status
- Challenge (web paths)

## 4. Disclosure and ToS

- Antigravity is connected via ACP/headless only; token extraction is prohibited.
- Gemini web/shim levels are excluded (A-049); use the Gemini API, GCP OAuth, or Antigravity ACP.
- Antigravity terms must be re-checked before release.

## 5. Fixtures and tests

- generateContent stream fixture with functionCall/thoughtSignature
- GCP OAuth fixture
- Antigravity ACP initialize fixture
- `agy -p` stream-json fixture

## 6. Open unknowns

- Antigravity keyring entry naming and token lifetime
- ACP auth-method coverage beyond the listed IDs
- Gemini web selectors
- Coding-plan entitlements

## 7. Sources (accessed 2026-12-01)

- https://ai.google.dev/gemini-api/docs
- https://aistudio.google.com/api-reference/generate-content
- https://developers.google.com/identity/protocols/oauth2/native-app
- https://antigravity.google/docs/cli/acp/
- https://antigravity.google/docs/cli/headless/
- https://antigravity.google/docs/install/
- https://antigravity.google/terms

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.