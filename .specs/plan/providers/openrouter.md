# Provider Playbook — OpenRouter

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented; no live login) · Release: release-blocking v1

## 1. Products and accounts

- OpenRouter API (OpenAI-compatible relay)

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | Manual API key + base URL | official (documented) | Create an OpenRouter key; set base URL and required headers; select a model. | Keychain | https://openrouter.ai/api/v1 | Models list + streamed turn. | none |

## 3. Diagnostics checklist

- Key validity
- Model availability
- Rate limit
- Provider status

## 4. Disclosure and ToS

- Relay routing and provider policies apply.

## 5. Fixtures and tests

- OpenRouter stream fixture

## 6. Open unknowns

- Per-model tool support

## 7. Sources (accessed 2026-12-01)

- https://openrouter.ai/docs

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
