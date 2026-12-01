# Provider Playbook — Anthropic / Claude

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented by OmniRoute@cc595e5; not live-tested by AXION) · Release: release-blocking v1

## 1. Products and accounts

- Claude.ai subscription (web).
- Claude API (Messages).
- Claude Code CLI (setup-token or browser login).

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Third-party subscription OAuth | `unofficial (policy-prohibited)` | Do not offer Claude.ai login by default; show the policy and use L2/L3. If the owner enables it, record disclosure first. | - | claude.ai OAuth | Refused unless owner-enabled with disclosure. | L2/L3 |
| L1 | Local credential reuse | `unofficial (policy-prohibited)` | Read `~/.claude/.credentials.json` or the macOS Keychain item read-only; never write back. | Source store (copy only) | Claude Code store | Source CLI still works; disclosure recorded. | L2/L3 |
| L2 | Manual capture | `official (API key) / setup-token` | **API key:** console key. **Setup token:** run `claude setup-token` on a logged-in machine; paste the `sk-ant-oat01-...` token; AXION validates with a `max_tokens:1` request. | Keychain | `https://api.anthropic.com/v1/messages` | Stream + usage; setup-token validation succeeds. | L3 |
| L3 | Unmodified Claude Code binary | `tolerated (clean path)` | Host the installed, unmodified Claude Code binary over its supported interface; do not route subscription tokens. | Claude Code login state | Claude Code CLI | Turn completes; binary unmodified. | L2 |
| L4 | Own OAuth client | `untested` | No public client registration known; verify. | - | - | - | L3 |
| L5 | Fingerprint | `fragile` | Apply `anthropic-version`, beta, and UA headers from the capability file. | Target credential | Anthropic headers | Request succeeds; mismatch logged. | L2 |
| L6 | Shim over claude.ai | `unofficial (third-party reference)` | Paste the **full Cookie request header** (or bare session value); resolve org via `GET /api/organizations`; post to `/api/organizations/{org}/chat_conversations/{id}/completion`; handle Cloudflare with the browser pool; keep the same Chrome UA/TLS/JA3 as the cookie. | Keychain cookie jar; pooled browser context | `https://claude.ai/api/...`; direct TLS or Playwright | Completion streams; challenge detected/fallback works. | L7 |
| L7 | Browser transport | `unofficial` | Drive the signed-in claude.ai UI in the isolated profile; extract the answer from the page. | Browser profile | claude.ai | A turn streams; takeover works. | Manual API key |

### How to connect (manual capture)

1. **API key:** console → create key → paste → test.
2. **Claude Code setup-token (recommended for headless):** on a logged-in machine run `claude setup-token`; copy the `sk-ant-oat01-...` token (valid one year, `user:inference` scope); paste; AXION validates with `max_tokens:1`. There is no refresh token; on 401 run the command again and replace.
3. **Claude web (unofficial):** sign in at `claude.ai` → DevTools → Network → open a conversation request → copy the full `Cookie` request header → paste → test. Cloudflare binds `cf_clearance` to UA/TLS/JA3/IP, so AXION must keep one fingerprint for the whole session; if challenged, use the browser pool.
4. **Claude Code binary:** use the installed, unmodified binary; never extract tokens for direct third-party use.

### Wire facts
- Claude web: org resolution `GET https://claude.ai/api/organizations`; completion/retry endpoints under `/chat_conversations/{id}`; SSE ends at `message_stop`; strict parsing (LF/CRLF, multiline data, 16 MiB cap).
- Cloudflare: challenge detection via `cf-mitigated: challenge`, "Just a moment", `cf-chl`/`challenge-platform`; cookies stay inside the browser context; never export a browser-solved cookie to the direct client.
- Setup token: `sk-ant-oat01-...`, one-year lifetime, `user:inference` scope; no profile/usage access; no refresh.

## 3. Diagnostics checklist
- Policy status and disclosure
- Token type/expiry, org id, conversation id
- Fingerprint consistency (UA/TLS/JA3/IP)
- Cloudflare challenge state
- Plan quota and spend-cap semantics

## 4. Disclosure and ToS
- Third-party Claude.ai login/token routing is policy-prohibited; all levels are shown equally per G0, with the ToS status visible.
- Setup-token and the unmodified binary are the clean paths.
- Account restriction risk applies to unofficial levels.

## 5. Fixtures and tests
- Messages stream; tool use; cache usage; setup-token validation; Claude web completion/retry; challenge fixture.

## 6. Open unknowns
- `cf_clearance` lifetime and browser-pool behavior across OSes; setup-token revocation semantics; exact web DOM selectors.

## 7. Sources (accessed 2026-12-01)
- https://code.claude.com/docs/en/legal-and-compliance
- https://platform.claude.com/docs/en/api/messages.md
- https://platform.claude.com/docs/en/api/errors.md
- `cheaper-inference/OmniRoute@cc595e5`: `docs/providers/CLAUDE_WEB.md`, `docs/providers/CLAUDE_CODE_SETUP_TOKEN.md`, `open-sse/executors/claude-web/`, `open-sse/config/claudeWebFingerprint.ts`

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
