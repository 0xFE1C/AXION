# R03 - Subscription Connectivity

Status: **Partial** - wire, consent, and policy facts were verified from primary docs; **no credential
was exercised and no stream was tested**. Everything is "documented", nothing is "live-verified".
Access date for all sources: 2026-12-01.

## 1. Findings per provider

### OpenAI

- **SIWC no longer needs a partner client ID.** Initial registration uses
  `client_id=dynamic_agent_client`, `agent_name_hint`, and a per-host `ext_agent_host_id` at
  `https://auth.openai.com/api/accounts/authorize`, PKCE S256, loopback `127.0.0.1` (port may vary,
  path may not), scopes `openid profile email offline_access resource.invoke chatgpt.tokens.use.direct`,
  `resource=https://api.openai.com/v1`. The callback returns an issued `oaiapp_...` client ID that
  must be persisted per account.
- **Preview limitations:** `store:false` and `stream:true` are required; `max_output_tokens`,
  `temperature`, `previous_response_id`, `background`, and hosted tools/MCP/file search/code
  interpreter/computer use are rejected. Enforce these at serialization time.
- L1 `~/.codex/auth.json` and L3 Codex app-server remain documented prior paths, not re-verified.
- L4 "own OAuth client" is effectively subsumed by dynamic registration; L5 fingerprints remain a
  versioned fallback.

### Anthropic

- **Policy (documented):** hosting an **unmodified Claude Code binary** is allowed, but third parties
  may **not** offer Claude.ai login, collect or intermediate Claude.ai tokens, or route requests
  through Free/Pro/Max/Ultra credentials. Agent SDK work must use API keys.
- Consequence: L0/L1/L2 subscription token reuse is **policy-prohibited**. Per seed Article IV.3 and
  the reach-over-purity rule, AXION may still expose it only as an `unofficial` level with a plain
  disclosure; the cleanest path is L3 (host the unmodified Claude Code binary over its supported
  interface) or API-key mode. **Owner decision at G0 (2026-12-01): all ladder levels are presented
  equally; the ToS status is shown, not used to hide or demote a level, and disclosure is mandatory
  before enabling a non-official level.**
- Prior credential paths (`~/.claude/.credentials.json`, macOS Keychain) are recorded but not
  re-verified and must never be moved or written back.

### Google Gemini

- **Consumer Gemini CLI login ended 18 June 2026** for Code Assist individuals, Pro/Ultra, and Gemini
  CLI. The old `~/.gemini/oauth_creds.json` consumer path is therefore **obsolete**, not merely
  fragile.
- Working paths: API key (L2); Gemini CLI with an API key or the Antigravity/ACP family (L3); an own
  GCP OAuth client (L4). Do not present the removed consumer path as available.

### GitHub Copilot

- **Microsoft Copilot SDK** (MIT) has an official `copilot-sdk` Rust crate, v2 GA. It loads a native
  runtime in-process over a C ABI JSON-RPC (protocol-4) with **no crash isolation and no sandbox**, or
  spawns `copilot-runtime`/connects over TCP.
- Auth: stored `copilot` CLI OAuth, OAuth GitHub App user token, `COPILOT_GITHUB_TOKEN`/`GH_TOKEN`/
  `GITHUB_TOKEN`, or BYOK.
- AXION must wrap the SDK behind a process/port boundary and sandbox it; linking the in-process
  runtime directly would violate the ports-and-adapters rule.

### Ollama, OpenRouter, Token Harbor, custom relays

- Ollama: local API, no subscription ladder.
- OpenRouter: API-key relay with base URL/headers.
- Token Harbor: **unknown** (open decision #3).
- Custom relays: the user-defined adapter escape hatch (feature 022).

## 2. Ladder implications

| Level | OpenAI | Anthropic | Gemini |
| --- | --- | --- | --- |
| L0 official OAuth | Documented (dynamic registration) | Prohibited for third-party subscription login | Removed for consumers (2026-06-18) |
| L1 local credential reuse | Documented (`~/.codex/auth.json`) | Policy-prohibited; unofficial only with disclosure | Obsolete consumer path |
| L2 manual capture | API key official; session token unofficial | API key official; Claude.ai token prohibited | API key official |
| L3 provider binary | Codex app-server documented | **Recommended** (unmodified Claude Code binary) | CLI with API key or Antigravity/ACP |
| L4 own OAuth client | Dynamic registration covers this | Not available | Own GCP client documented |
| L5 fingerprint | Fragile, versioned | Fragile | Fragile |
| L6 shim | Fragile | Fragile | Fragile |
| L7 browser | Fragile | Fragile | Fragile |

## 3. Recommendation

- Record compliance status and never block a working level, but make the **blessed default** L3 for
  Anthropic, L0/API-key for OpenAI, and API-key/ACP for Gemini.
- Implement disclosure before any non-official level is enabled (REQ-005-09).
- Treat the Copilot SDK as an external process with a sandbox, never in-process.
- Re-verify all four providers before the release gate; no green claim exists yet.

## 4. Risks and open questions

- No live token, stream, or entitlement check; eligibility and quota are hypotheses.
- Anthropic policy may change; keep the capability file able to disable a level.
- OpenAI SIWC preview restrictions are strict and may change.
- Gemini's Antigravity/ACP surface needs an ADR and a spike.
- Accounts per provider remains open; the v1 provider list is decided at G0 (OpenAI, Anthropic, Gemini, Ollama, OpenRouter). Token Harbor remains pending #3.

## 5. References

- OpenAI SIWC sign-in:
  https://developers.openai.com/siwc/token-sharing-open-source/sign-in.md
- OpenAI SIWC preview limitations:
  https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md
- Codex app-server: https://learn.chatgpt.com/docs/app-server.md
- Anthropic compliance: https://code.claude.com/docs/en/legal-and-compliance
- Gemini CLI deprecation:
  https://developers.google.com/gemini-code-assist/docs/deprecations/code-assist-individuals
- Copilot SDK: https://raw.githubusercontent.com/github/copilot-sdk/main/README.md
- Prior inputs: `docs/research/03-provider-integrations.md` (2026-11-30).

## 6. Acceptance bar

Every listed provider needs at least one level green in CI (S-09) before release. This finding stays
**Partial** until then.
