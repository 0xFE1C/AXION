# Provider Playbook — Ollama (local)

Status: **Draft (CR-001)** · Last verified: 2026-12-01 (documented; no live login) · Release: local runtime (no ladder)

## 1. Products and accounts

- Ollama local API (OpenAI-compatible)

## 2. L0-L5 matrix

| Level | Technique | Status | Exact steps | Credential location | Endpoint/protocol | Verification | Fallback |
| --- | --- | --- | --- | --- | --- | --- | --- |
| - | Local API | official (documented) | Detect the local Ollama endpoint; list models; use it for local/offline turns and degradation. | None | http://127.0.0.1:11434 | A local stream completes; hardware capability check passes. | Manual text input |

## 3. Diagnostics checklist

- Ollama running
- Model available
- Hardware capability
- Disk/memory

## 4. Disclosure and ToS

- No subscription reuse; local data stays on device.

## 5. Fixtures and tests

- Local stream fixture

## 6. Open unknowns

- Curated model list
- Hardware check thresholds

## 7. Sources (accessed 2026-12-01)

- https://docs.ollama.com/api/openai-compatibility

---
No credential value, cookie, or token belongs in this file. A missing step is a blocked report, not a guess.
