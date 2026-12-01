# Provider Playbook — OpenAI / ChatGPT

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented; no live login) · Release: release-blocking v1

## 1. Products and accounts

- ChatGPT subscription (web)
- OpenAI API: Chat Completions and Responses
- Codex CLI / App Server

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Official OAuth (SIWC) | official (documented) | Register with client_id=dynamic_agent_client, agent_name_hint, ext_agent_host_id at auth.openai.com; PKCE S256; loopback 127.0.0.1; persist the returned oaiapp_ client id. | Issued client id + refresh token in keychain | https://auth.openai.com/api/accounts/authorize; resource=https://api.openai.com/v1 | Run the SIWC sign-in fixture; a streamed Responses turn succeeds with store:false and stream:true. | L2 API key |
| L1 | Local credential reuse | unofficial (documented) | Read ~/.codex/auth.json read-only; refresh through the provider endpoint; re-read on rotation; never write back. | ~/.codex/auth.json (copy only) | Codex CLI auth format | Source CLI still authenticates after AXION imports the credential. | L2 or L3 |
| L2 | Manual API key | official | Create a key in the OpenAI dashboard; store it in the keychain; select a model. | OS keychain | https://api.openai.com/v1 | Models list + one streamed turn; usage recorded. | none |
| L3 | Codex binary as subprocess | tolerated (documented) | Launch the installed Codex app-server over JSON-RPC/JSONL; initialize, thread/start, turn/start, turn/interrupt. | Codex CLI login state | learn.chatgpt.com/docs/app-server | A turn completes; an interrupt returns status=interrupted; -32001 is handled with backoff. | L2 |
| L4 | Own OAuth client | n/a | Subsumed by SIWC dynamic registration. | - | - | - | L0 |
| L5 | Fingerprint matching | fragile | Apply the versioned header/UA table from the capability file. | Same credential as the target level | Provider headers | Request succeeds with the pinned fingerprint; mismatch is logged redacted. | L2 |
| L6 | Local shim over chatgpt.com | fragile | Use the isolated browser profile cookie jar; data-driven rules; re-frame SSE; challenge solve. | Keychain-backed cookie jar | chatgpt.com web surface | Fixture replay produces normalized events; challenge resumes. | L7 |
| L7 | Browser transport | fragile | Drive the logged-in web UI in the persistent profile; extract the answer from the DOM. | Browser profile | chatgpt.com | A turn streams into the transcript; takeover works. | Manual capture |

## 3. Diagnostics checklist

- Token validity and expiry
- Endpoint and resource
- Fingerprint version
- Quota/plan limits
- Provider status page
- Bot challenge

## 4. Disclosure and ToS

- Non-official levels reuse a subscription session; quota may be shared and the account may be restricted.
- The level can break without notice.

## 5. Fixtures and tests

- SIWC sign-in fixture
- Responses stream fixture
- Chat Completions compatibility fixture
- Codex app-server turn/interrupt fixture

## 6. Open unknowns

- SIWC eligibility per plan
- Quota semantics
- Exact web selectors

## 7. Sources (accessed 2026-12-01)

- https://developers.openai.com/siwc/token-sharing-open-source/sign-in.md
- https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md
- https://learn.chatgpt.com/docs/app-server.md
- https://developers.openai.com/api/docs/guides/migrate-to-responses.md

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
