# Provider Compliance Map

Status: Draft (Phase 0 map, not a verdict) · Structural update: 2026-12-01
Rules: seed §1.7/§8.6 · [constitution](../constitution.md) Article IV

**Nothing in this file is a live verification.** "Documented" means official docs or prior research
describe the path; it does not mean AXION has a passing end-to-end test. Green status requires S-09
evidence (Phase 3) and is a release gate (seed §2.5). The v1 release-blocking list is decided at G0: OpenAI, Anthropic, Gemini, Ollama, and OpenRouter.
Kimi and Z.ai are supported but **not release-blocking** in v1 (CR-001). Accounts per provider remains open.

Status labels: `official` · `tolerated` · `unofficial` · `fragile` · `untested` · `n/a`.
Compliance is recorded and shown but never blocks a working level (Article IV.3); the owner decides
the release stance.

**Owner decision CR-002 (2026-12-01):** cookie, localStorage-token, storageState capture, and browser
web transport (L6/L7) are excluded in v1 (A-049). L6/L7 rows below are reference-only, not supported paths.

## Verified updates (2026-12-01)

1. **Gemini CLI consumer login ended 18 June 2026.** The `~/.gemini/oauth_creds.json` consumer path is
   obsolete. Use API keys, Gemini CLI with an API key, the Antigravity/ACP family, or an own GCP OAuth
   client.
2. **Anthropic policy:** hosting an unmodified Claude Code binary is allowed; third-party Claude.ai
   login, token collection/intermediation, and routing through Free/Pro/Max credentials are not.
   Owner decision (G0): all ladder levels are presented equally; the ToS status is shown, not used to
   hide or demote a level. L3 remains the cleanest path, and L0/L1/L2 subscription reuse is
   `unofficial` with disclosure.
3. **OpenAI SIWC uses dynamic client registration** (`dynamic_agent_client`, per-host
   `ext_agent_host_id`, PKCE S256, loopback `127.0.0.1`); the callback issues an `oaiapp_...` client ID
   stored per account. Preview requires `store:false`, `stream:true`, and rejects several parameters.
4. **Microsoft Copilot SDK** is MIT with a Rust crate; its in-process runtime has no crash isolation
   or sandbox, so AXION must wrap it in a process/port boundary.

## OpenAI

Last verified: never live · Prior evidence: 2026-11-30, refreshed 2026-12-01 · Spike: S-09 · Green: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0 | Official OAuth / device flow (SIWC) | `official` (documented) | OpenAI SIWC sign-in docs | unknown | Dynamic registration; eligibility/quota unverified. |
| L1 | Local credential reuse (`~/.codex/auth.json`) | `unofficial` (documented) | Codex CLI docs; prior research | unknown | Read-only copy; refresh via provider endpoint. |
| L2 | Manual capture (API key) | `official` | OpenAI API docs | unknown | API-key mode is unconditional (Art. IV.1). |
| L3 | Codex binary as subprocess (app-server) | `tolerated` (documented) | `openai/codex` app-server docs | unknown | JSON-RPC/JSONL; interrupt/steer/compact. |
| L4 | Own OAuth client | `n/a` | — | — | Subsumed by SIWC dynamic registration. |
| L5 | Client fingerprint matching | `fragile` | Codex headers/source | unknown | Versioned table (ADR-0007). |
| L6 | Shim over chatgpt.com | `unofficial` | R03b | — | Cookie → Playwright storageState; headed Chrome/CDP; tunnel for tools; disclosure. |
| L7 | Browser-driven transport | `fragile` | — | — | Slowest; survives while the web UI exists. |

Preview restrictions: `store:false`, `stream:true`; rejects `max_output_tokens`, `temperature`,
`previous_response_id`, `background`, hosted tools/MCP/file search/code interpreter/computer use.

## Anthropic

Last verified: never live · Prior evidence: 2026-11-30, policy refreshed 2026-12-01 · Spike: S-09 · Green: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0 | Official third-party OAuth | `unofficial` (policy-prohibited) | Claude compliance docs | unknown | Third-party Claude.ai login is not allowed. |
| L1 | Local credential reuse | `unofficial` (policy-prohibited) | Prior research | unknown | Never move/write back; disclosure required if shipped. |
| L2 | Manual capture | `official` (API key / setup-token) | Anthropic docs; R03b | unknown | `claude setup-token` yields a one-year `sk-ant-oat01-` token; validate with `max_tokens:1`. |
| L3 | Unmodified Claude Code binary as subprocess | `tolerated` (clean path) | Claude compliance docs | unknown | Host the unmodified binary; no token routing. |
| L4 | Own OAuth client | `untested` | — | — | Availability unlikely; verify. |
| L5 | Fingerprint matching | `fragile` | Claude Code docs (READ-ONLY) | unknown | Versioned and server-gated. |
| L6 | Shim over claude.ai | `unofficial` | R03b | — | Cookie + org `/api/organizations` + conversation endpoint; Cloudflare/TLS fingerprint; disclosure. |
| L7 | Browser transport | `fragile` | — | — | Logged-in profile + DOM extraction. |

Policy excerpt (paraphrase, access 2026-12-01): third parties may not offer Claude.ai login, collect
or intermediate Claude.ai tokens, or route through subscription credentials; Agent SDK use requires
API keys. Record the exact ToS text at G1.

## Google Gemini

Last verified: never live · Prior evidence: 2026-11-30, refreshed 2026-12-01 · Spike: S-09 · Green: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0 | Google OAuth (consumer) | `n/a` (removed 2026-06-18) | Gemini CLI deprecation page | — | Consumer login no longer exists. |
| L1 | Local credential reuse (`~/.gemini/oauth_creds.json`) | `n/a` (obsolete) | Same | — | Do not present as available. |
| L2 | Manual API key | `official` | AI Studio / Gemini API docs | unknown | Clean path. |
| L3 | Gemini CLI with API key / Antigravity ACP | `tolerated` (documented) | Gemini CLI / Antigravity docs | unknown | Verify the current CLI surface. |
| L4 | Own GCP OAuth client | `official` (documented) | Google OAuth native-app docs | unknown | Requires GCP project + consent screen. |
| L5 | Fingerprint matching | `fragile` | Gemini CLI source/docs | unknown | Versioned headers. |
| L6 | Shim over Gemini web | `fragile` | — | — | R14. |
| L7 | Browser transport | `fragile` | — | — | — |

## Kimi / Moonshot AI

Last verified: never live · Evidence: R03a (2026-12-01) · Release: supported, not release-blocking v1

| Level | Technique | Status | Evidence pointer | Notes |
| --- | --- | --- | --- | --- |
| L0 | Kimi Code device flow | `official` (public client id) | R03a; R03b; Kimi Code docs | `auth.kimi.com` device authorization; public `kimi_id` client. |
| L1 | Local credential reuse (`~/.kimi-code/`) | `partial` | R03a | Exact token file not documented; manual capture required. |
| L2 | Moonshot API key | `official` | R03a; platform.kimi.ai docs | Chat/Responses/Messages; `.ai` and `.cn` keys separate; coding API at `api.kimi.com/coding/v1`. |
| L3 | `kimi acp` / `kimi -p` / `kimi web` | `tolerated` (documented) | R03a; Kimi Code CLI/ACP docs | ACP v1 stdio; stream-json; local REST/WS bearer. |
| L4 | Own OAuth client | `unknown` | R03a | No public client registration documented. |
| L5 | Fingerprint matching | `n/a` | R03a | Do not present. |
| L6 | Shim over kimi.ai | `unofficial` | R03a/R03b; Kimi ToS 3.4(9) | Token from localStorage `access_token`/`kimi-auth`; Connect-RPC; third-party reference; disclosure. |
| L7 | Browser transport | `unofficial` | R03a/R03b | Same; browser profile path. |

## Z.ai / Zhipu GLM

Last verified: never live · Evidence: R03a (2026-12-01) · Release: supported, not release-blocking v1

| Level | Technique | Status | Evidence pointer | Notes |
| --- | --- | --- | --- | --- |
| L0 | Official OAuth/device | `unknown` | R03a | No OAuth/device flow documented; keys only. |
| L1 | Local credential reuse | `not publicly documented` | R03a | Manual capture required. |
| L2 | GLM API key (Standard/Coding Plan) | `official` | R03a; docs.z.ai | Standard `api.z.ai/api/paas/v4`; Coding Plan Anthropic/OpenAI endpoints; key type determines billing. |
| L3 | Provider binary | `unknown` | R03a | ZCode is a GUI ADE; no CLI/ACP documented. |
| L4 | Own OAuth client | `unknown` | R03a | None documented. |
| L5 | Fingerprint matching | `n/a` | R03a | Do not present. |
| L6 | Shim over chat.z.ai | `unofficial (ToS-prohibited)` | R03a/R03b; owner 2026-12-01 | JWT from localStorage `token`; userId from JWT; captcha; owner-enabled, default off. |
| L7 | Browser transport | `unofficial (ToS-prohibited)` | R03a; owner 2026-12-01 | Same; owner-enabled only. |

**Antigravity (R03a):** connect only via `agy acp`/`agy -p` (L3); extracting OAuth tokens/entitlements for direct third-party use is prohibited by ToS §6. The Gemini API key is a separate product, not an Antigravity entitlement.

## GitHub Copilot

Last verified: never live · Prior evidence: 2026-11-30, refreshed 2026-12-01 · Spike: S-09 · Green: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0 | GitHub OAuth / device flow | `official` (documented) | GitHub OAuth docs; Copilot SDK auth | unknown | Scopes and entitlement unverified. |
| L1 | Local credential reuse (copilot CLI OAuth) | `untested` | Copilot SDK README | — | Store location needs verification. |
| L2 | Manual capture (PAT) | `official` (documented) | GitHub token docs | unknown | Fine-grained PAT scopes. |
| L3 | Microsoft Copilot SDK (MIT) | `tolerated` (documented) | `copilot-sdk` Rust crate | unknown | In-process runtime has no isolation; wrap in a process/sandbox. |
| L4 | GitHub App | `official` (documented) | GitHub App docs | unknown | App installation + user token flow. |
| L5 | Fingerprint matching | `untested` | — | — | Verify. |
| L6 | Shim | `n/a` | — | — | Prefer API/SDK paths. |
| L7 | Browser transport | `fragile` | — | — | Last resort. |

## Ollama (local)

| Path | Status | Evidence | Notes |
| --- | --- | --- | --- |
| Local OpenAI-compatible API | `official` (documented) | Ollama compatibility docs | Degradation target (REQ-023-01/03). |

No green claim until a local end-to-end turn is recorded.

## OpenRouter (API-key relay)

| Path | Status | Evidence | Notes |
| --- | --- | --- | --- |
| API key + custom base URL/headers | `official` (documented) | OpenRouter docs | Feature 004/022. |
| Subscription ladder | `n/a` | — | Not applicable unless OpenRouter adds one. |

## Token Harbor

| Level | Status | Evidence | Notes |
| --- | --- | --- | --- |
| all | `untested` | — | **[NEEDS CLARIFICATION: API style, base URL, auth, and whether a subscription path exists - open decision #3, G1]** |

## Microsoft Graph (data connector, not a model provider)

| Path | Status | Evidence | Notes |
| --- | --- | --- | --- |
| Entra public client + PKCE, delegated scopes | `official` (documented) | Microsoft Entra docs; `docs/research/03` | `Files.Read` is reference-based; AXION must bound selections. |
| Write paths | `official` (documented) | Graph docs | Separate consent per tenant/admin policy. |

## Custom relay / user-defined adapter

Always available as the escape hatch (REQ-022-01): base URL, method, header template, body transform,
response mapping, live test. User-owned, so no provider status applies. Export/import is JSON without
secrets.

## Release gate

Every provider on the final release-blocking list must show at least one level with a passing
end-to-end test at release time (seed §2.5, Article IV.7). Re-verify before release; provider terms and
endpoints change without notice.
