# Threat Model

Status: Draft placeholder (Phase 3, before G3) · Constitution Article III, seed §1.10

## Assets

User files and workspaces; provider credentials and subscription tokens; test credentials in the
secrets vault; transcripts and session history; audit log; signing keys; downloaded runtimes.

## Trust boundaries

1. Model output and tool arguments (untrusted).
2. Tool output, web pages, emulator text, documents, MCP results (untrusted **data**, never
   instructions).
3. OS sandbox boundary (Landlock/seccomp, Seatbelt, restricted token/AppContainer).
4. Keychain boundary (secrets never enter redb/logs/screenshots).
5. Extension boundary (skills, MCP servers, custom adapters).
6. Third-party references under `.references/` (untrusted code; never executed).

## Primary threats

Prompt injection through untrusted content; data exfiltration via network tools; secret leakage in
logs/crash dumps; sandbox escape; malicious skill or MCP server; browser takeover during agent
control; credential reuse breaking the source application; capability-file tampering; supply-chain
compromise of downloaded runtimes.

## Mitigations (to be specified)

Permission tiers with no self-escalation; fresh approval after untrusted content for destructive/
exfiltrating actions; egress allowlist; secret redaction; append-only audit log; kill switch ≤ 1 s;
signed capability file with offline fallback; checksum-pinned downloads with explicit consent;
source-app-safe credential copying.

Threat-model review is a gate item for M4 and the release checklist.
