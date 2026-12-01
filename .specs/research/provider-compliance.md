# Provider Compliance Map

Status: Draft (Phase 0 map, not a verdict) · Last structural update: 2026-12-01
Rules: seed §1.7/§8.6 · [constitution](../constitution.md) Article IV

**Nothing in this file is a live verification.** "Documented" means prior research or official
docs describe the path; it does not mean AXION has a passing end-to-end test. Green status
requires S-09 evidence (Phase 3) and is a release gate (seed §2.5). The release-blocking provider
list and accounts-per-provider count are open decision #4 (G1) and are not decided here.

Status labels: `official` · `tolerated` · `unofficial` · `fragile` · `untested` · `n/a`.
Prior evidence: [`docs/research/03-provider-integrations.md`](../../docs/research/03-provider-integrations.md)
(sources accessed 2026-11-30; not re-verified by this session).

## OpenAI

Last verified: never live · Prior evidence: 2026-11-30 · Spike: S-09 (planned) · Green level: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0 | Official OAuth / device flow ("Sign in with ChatGPT") | `official` (documented) | OpenAI SIWC docs; `docs/research/03` | unknown | Eligibility and consent flow must be verified. |
| L1 | Local credential reuse (`~/.codex/auth.json`) | `unofficial` (documented) | Codex CLI docs; `docs/research/03` | unknown | Read-only copy; refresh via provider endpoint. |
| L2 | Manual capture (API key or session token) | `official` (API key) | OpenAI API docs | unknown | API-key mode is unconditional (Art. IV.1). |
| L3 | Codex binary as subprocess (app-server) | `tolerated` (documented) | `openai/codex@ae78265…`; app-server README | unknown | Needs process-tree kill and session resume. |
| L4 | Own OAuth client | `untested` | — | — | Public client registration availability unknown. |
| L5 | Client fingerprint matching | `fragile` | Codex headers/source | unknown | Versioned per-provider fingerprint table (ADR-0007). |
| L6 | Local translation shim over web surface | `fragile` | — | — | Feeds R14/ADR-0023; ToS risk disclosure required. |
| L7 | Browser-driven transport | `fragile` | — | — | Slowest; survives while the web UI exists. |

ToS excerpt: not captured. Disclosure text: pending. Open issues: quota semantics per plan; SIWC
preview limitations.

## Anthropic

Last verified: never live · Prior evidence: 2026-11-30 · Spike: S-09 (planned) · Green level: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0 | Official third-party OAuth | `untested` | Anthropic docs | — | Third-party subscription OAuth availability unclear. |
| L1 | Local credential reuse (`~/.claude/.credentials.json`, macOS Keychain) | `unofficial` (documented) | `docs/research/03` | unknown | Source CLI must keep working after copy (REQ-005-03). |
| L2 | Manual capture (API key or session token) | `official` (API key) | Anthropic API docs | unknown | API-key mode unconditional. |
| L3 | Claude Code binary as subprocess | `tolerated` (documented) | Claude Code docs | unknown | Interface: interactive/stream-json; ACP adapter TBD. |
| L4 | Own OAuth client | `untested` | — | — | Self-registration unlikely; verify. |
| L5 | Fingerprint matching (`anthropic-version`, beta, UA) | `fragile` | Claude Code source/docs (READ-ONLY) | unknown | Header set is versioned and server-gated. |
| L6 | Shim over claude.ai | `fragile` | — | — | R14; disclosure required. |
| L7 | Browser transport | `fragile` | — | — | Requires logged-in profile and DOM extraction. |

ToS excerpt: not captured. Open issues: subscription-use policy, rate-limit semantics per plan.

## Google Gemini

Last verified: never live · Prior evidence: 2026-11-30 · Spike: S-09 (planned) · Green level: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0 | Google OAuth (installed-app/public client) | `official` (documented) | Google OAuth native-app docs; Gemini CLI | unknown | Scopes and client constants must be current. |
| L1 | Local credential reuse (`~/.gemini/oauth_creds.json`) | `unofficial` (documented) | Gemini CLI docs; `docs/research/03` | unknown | Copy + refresh; never write back. |
| L2 | Manual capture (API key) | `official` | AI Studio / Gemini API docs | unknown | API key unconditional. |
| L3 | Gemini CLI as subprocess | `tolerated` (documented) | `google-gemini/gemini-cli` (verify) | unknown | subprocess/stream-json. |
| L4 | Own OAuth client in GCP | `official` (documented) | GCP console; Entra-style self-registration | unknown | Requires project setup and consent screen. |
| L5 | Fingerprint matching | `fragile` | Gemini CLI source/docs | unknown | Versioned headers. |
| L6 | Shim over Gemini web | `fragile` | — | — | R14. |
| L7 | Browser transport | `fragile` | — | — | — |

Open issues: Terms for subscription use; code-assist plan changes noted in `docs/research/03`.

## GitHub Copilot

Last verified: never live · Prior evidence: 2026-11-30 · Spike: S-09 (planned) · Green level: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0 | GitHub OAuth / device flow | `official` (documented) | GitHub OAuth docs; Copilot SDK auth | unknown | Scopes and Copilot entitlement checks. |
| L1 | Local credential reuse (gh/copilot stores) | `untested` | — | — | Store locations need verification. |
| L2 | Manual capture (PAT) | `official` (documented) | GitHub token docs | unknown | Fine-grained PAT scopes. |
| L3 | Copilot CLI/extension as subprocess | `untested` | Copilot SDK docs | — | Platform/runtime support must be checked. |
| L4 | GitHub App | `official` (documented) | GitHub App docs | unknown | App installation and user token flow. |
| L5 | Fingerprint matching | `untested` | — | — | Copilot Chat extension (verify license) may inform. |
| L6 | Shim | `n/a` | — | — | Prefer API/CLI paths. |
| L7 | Browser transport | `fragile` | — | — | Last resort. |

## Ollama (local)

Last verified: never live · Prior evidence: 2026-11-30 · Spike: none · Green level: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L0–L7 | Subscription ladder | `n/a` | — | — | Local runtime; no subscription ladder. |
| — | Local API (OpenAI-compatible) | `official` (documented) | Ollama OpenAI compatibility docs | unknown | Used as degradation target (REQ-023-01/03). |

Open issues: hardware capability check and curated model list (REQ-002-05); no green claim until
a local end-to-end turn is recorded.

## OpenRouter (API-key relay)

Last verified: never live · Prior evidence: 2026-11-30 · Spike: S-09 (not required) · Green level: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| L2 | Manual API key | `official` (documented) | OpenRouter docs | unknown | Treated as OpenAI-compatible base URL + headers. |
| L2 | Custom base URL/headers | `official` | Feature 004/022 | unknown | Relay profiles. |
| L0/L1/L3–L7 | Subscription paths | `n/a` | — | — | Not applicable unless OpenRouter adds a subscription. |

## Token Harbor

Last verified: never live · Prior evidence: none · Spike: none · Green level: none

| Level | Technique | Status | Evidence pointer | Last worked | Notes |
| --- | --- | --- | --- | --- | --- |
| all | Unknown | `untested` | — | — | **[NEEDS CLARIFICATION: API style, base URL, auth, and whether a subscription path exists — open decision #3, G1]** |

## Microsoft Graph (data connector, not a model provider)

Last verified: never live · Prior evidence: 2026-11-30 · Spike: none

| Path | Status | Evidence pointer | Notes |
| --- | --- | --- | --- |
| Entra public client + PKCE, delegated scopes | `official` (documented) | Microsoft Entra docs; `docs/research/03` | `Files.Read` grants reference-based file access; AXION broker must bound selections. |
| Write paths | `official` (documented) | Graph docs | Require separate consent per tenant/admin policy. |

Not part of the model ladder; tracked here because `docs/research/03` covers it. Belongs to the
tool/connector feature, not the Connection Center ladder.

## Custom relay / user-defined adapter

Always available as the escape hatch (REQ-022-01): base URL, method, header template, body
transform, response mapping, live test. Status `official` by design because it is user-owned.
Import/export is JSON without secrets.

## Release gate

Every provider on the final release-blocking list must show at least one level with a passing
end-to-end test at release time (seed §2.5, Article IV.7). This file must be re-verified before
release; provider terms and endpoints change without notice.
