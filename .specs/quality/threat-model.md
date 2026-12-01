# Threat Model

Status: **Draft for G3 approval** · Last updated: 2026-12-01
Related: Constitution Article III, [ADR-0009](../decisions/ADR-0009-sandbox-per-os.md),
[ADR-0021](../decisions/ADR-0021-capability-file.md), [ADR-0023](../decisions/ADR-0023-shim-architecture.md),
OWASP Top 10 for LLM Applications 2025.

## 1. Assets

User files and workspaces; provider credentials and subscription tokens; test credentials; transcripts
and tool history; audit log; signing keys; downloaded runtimes (Android SDK, Chromium, pdfium);
capability-file signing key; automations and their permission profiles.

## 2. Actors and trust boundaries

| Boundary | Trust |
| --- | --- |
| Model output, tool arguments | Untrusted |
| Tool output, web pages, emulator text, documents, MCP/ACP results | Untrusted **data**, never instructions |
| Local user | Authorized principal; permissions are theirs |
| Extensions (skills, MCP servers, custom adapters) | Untrusted until reviewed/signed |
| OS sandbox | Enforcement boundary, weaker on some platforms |
| Keychain | Secret boundary; values never enter app data |
| Capability file | Signed but untrusted until verified |

## 3. Threats and mitigations

| Threat | Impact | Mitigations | Verification |
| --- | --- | --- | --- |
| Prompt injection via web/tool/document content | Exfiltration, destructive actions | Untrusted-data rule; fresh approval after untrusted content for destructive/exfiltrating actions; egress allowlist; domain scopes | Injection fixtures; approval tests |
| Secret leakage in logs/screenshots/crash dumps | Credential theft | Keychain-only; redaction; screenshot masking; no secrets in redb/tests | Secret scans in CI; redaction tests |
| Sandbox escape (shell/file tools) | Host compromise | Landlock+seccomp; App Sandbox; AppContainer+job object; capability tiers | S-06 escape suite; per-OS tests |
| Malicious skill or MCP server | Code execution, data theft | Signed registry; project-trust gating; directory allowlist; sandbox; annotations untrusted; per-tool permissions | Malicious-server/skill tests |
| Browser takeover / page impersonation | Account compromise | Isolated profile; visible AI-controlling indicator; click-to-takeover; domain rules | Browser safety test |
| Credential reuse breaks the source app | User lockout | Read-only copy; refresh via provider endpoint; never write back; source-integrity test | AC-005-03 test |
| Capability-file tampering / downgrade | Compromised routing | Ed25519 signature; revision monotonicity; last-good cache; audit | Signature/downgrade tests |
| Update supply chain | Malicious binary | Signed manifest/artifact; notarization/Authenticode; rollback; manual fallback | Tampered-update test |
| Shim local abuse | Local data theft / proxy abuse | Loopback-only; per-run bearer; keychain cookies; no public bind; rate limit | Shim auth tests (S-10) |
| Turn-queue replay/duplication | Duplicate effects | Idempotent turn ids; attempt ledger; backoff; user-visible state | S-11 network-pull test |
| Agent-team cross-contamination | Wrong-code changes | Isolated worktrees; reviewed merges; per-agent budgets | Team demo; merge review |
| Provider account restriction | User harm | Quota-only rotation; disclosure; L3 clean path; account health | Rotation tests; disclosure UI |

## 4. Platform guarantees (residual risk)

| OS | Confinement | Residual |
| --- | --- | --- |
| Linux >= 5.13 | Landlock fs; TCP with >= 6.7; seccomp | No sandbox below 5.13; unattended runs refused |
| macOS | App Sandbox for signed helper; Seatbelt best effort | No public hard guarantee for third-party confinement; state it plainly |
| Windows | AppContainer + restricted token + job object | Restricted-token fallback is weaker for files |

## 5. Review gates

- **M2:** permission engine, approvals, kill switch v1.
- **M4:** per-OS sandbox, egress allowlist, audit log, threat-model review.
- **M11:** release review with the release checklist and provider map.

## 6. Out of scope

Nation-state adversaries, physical access, compromised OS/keychain, provider-side breaches, and
malicious model weights. These are documented rather than claimed as mitigated.
