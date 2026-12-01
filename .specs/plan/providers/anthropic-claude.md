# Provider Playbook — Anthropic / Claude

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented; no live login) · Release: release-blocking v1

## 1. Products and accounts

- Claude.ai subscription
- Claude API (Messages)
- Claude Code CLI

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Third-party subscription OAuth | unofficial (policy-prohibited) | Do not offer Claude.ai login in AXION; show the policy and use L3 or API key. If the owner enables this level, record the disclosure first. | n/a | claude.ai OAuth | Refused unless the owner enables the level with disclosure. | L3 or L2 |
| L1 | Local credential reuse | unofficial (policy-prohibited) | Prior research records ~/.claude/.credentials.json and the macOS Keychain item; read-only, never write back. Policy-prohibited for third-party token routing. | ~/.claude/.credentials.json (copy only) | Claude Code store | Source CLI still works; disclosure recorded. | L3 or L2 |
| L2 | Manual capture | official (API key) / prohibited (Claude.ai token) | Use an Anthropic API key from the console; Claude.ai session tokens are not accepted for third-party use. | OS keychain | https://api.anthropic.com/v1/messages | A streamed Messages turn with tool use and usage split. | L3 |
| L3 | Unmodified Claude Code binary | tolerated (clean path) | Host the installed, unmodified Claude Code binary over its supported interface; do not route subscription tokens. | Claude Code login state | Claude Code CLI | A turn completes; the binary is unmodified; no token is collected. | L2 |
| L4 | Own OAuth client | untested | No public client registration is known; verify before use. | - | - | - | L3 |
| L5 | Fingerprint matching | fragile | Apply anthropic-version, beta, and UA headers from the capability file. | Same credential as the target level | Anthropic headers | Request succeeds; mismatch logged redacted. | L2 |
| L6 | Shim over claude.ai | unofficial | Cookie jar + CSRF + SSE re-framing; challenge solve; disclosure. | Keychain cookie jar | claude.ai | Fixture replay identical; challenge resumes. | L7 |
| L7 | Browser transport | fragile | Drive the logged-in web UI; extract DOM answers. | Browser profile | claude.ai | A turn streams; takeover works. | Manual capture |

## 3. Diagnostics checklist

- Policy status
- Token expiry
- Fingerprint header set
- Plan quota
- Provider status
- Challenge

## 4. Disclosure and ToS

- Third-party Claude.ai login/token routing is policy-prohibited; all levels are shown equally per G0 but the ToS status is visible.
- Account restriction risk.

## 5. Fixtures and tests

- Messages stream fixture
- Tool use fixture
- Cache usage fixture
- Claude Code subprocess fixture

## 6. Open unknowns

- Claude Code interface stability
- Own-client availability
- Exact web selectors

## 7. Sources (accessed 2026-12-01)

- https://code.claude.com/docs/en/legal-and-compliance
- https://platform.claude.com/docs/en/api/messages.md
- https://platform.claude.com/docs/en/api/errors.md

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
