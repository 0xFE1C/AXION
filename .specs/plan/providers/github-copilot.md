# Provider Playbook — GitHub Copilot

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented; no live login) · Release: tolerated (not blocking)

## 1. Products and accounts

- GitHub Copilot subscription
- Microsoft Copilot SDK (MIT, Rust)
- GitHub Copilot CLI/extension

## 2. L0-L7 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | GitHub OAuth/device flow | official (documented) | Use a GitHub OAuth/device flow with the documented scopes; check Copilot entitlement. | Keychain | github.com/login/device | Entitlement check + a Copilot turn. | L2 |
| L1 | Local credential reuse | untested | Read the stored copilot CLI OAuth state read-only if its location is verified. | copilot CLI store (verify) | - | - | L2 |
| L2 | Manual PAT | official (documented) | Use a fine-grained PAT with the required scopes; store in keychain. | Keychain | api.github.com | A Copilot turn succeeds. | L0 |
| L3 | Copilot SDK subprocess | tolerated (documented) | Wrap the MIT `copilot-sdk` Rust runtime in a process boundary; the in-process runtime has no sandbox or crash isolation. | SDK auth | copilot-sdk | A turn completes; a crash is contained. | L2 |
| L4 | GitHub App | official (documented) | Register a GitHub App; installation + user token flow. | Keychain | GitHub App API | App token obtains Copilot access. | L2 |
| L5 | Fingerprint matching | untested | Verify before use. | - | - | - | L2 |
| L6 | Shim | n/a | Prefer SDK/CLI paths. | - | - | - | L3 |
| L7 | Browser transport | fragile | Drive the logged-in web UI. | Browser profile | github.com/copilot | A turn streams. | Manual capture |

## 3. Diagnostics checklist

- GitHub entitlement
- Token scopes
- Copilot SKU
- SDK version
- Provider status

## 4. Disclosure and ToS

- Copilot terms and SKU gating apply.
- The in-process SDK runtime is not sandboxed; AXION wraps it.

## 5. Fixtures and tests

- Copilot SDK turn fixture
- GitHub OAuth fixture

## 6. Open unknowns

- Stored credential location
- Copilot SKU gating
- Rate-limit semantics

## 7. Sources (accessed 2026-12-01)

- https://docs.github.com/en/copilot
- https://raw.githubusercontent.com/github/copilot-sdk/main/README.md
- https://github.com/microsoft/vscode-copilot-chat

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
