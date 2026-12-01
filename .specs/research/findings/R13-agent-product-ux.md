# R13 - Agent Product UX

Status: **Covered** for the patterns; Cursor and Warp docs were not machine-readable, and no user
testing has been done.
Access date for all sources: 2026-12-01.

## 1. Findings

- **Zed:** per-tool `tool_permissions` with regex `always_allow`/`always_confirm`, default `allow`.
- **Claude Code:** tiered permissions (read-only = no prompt; Bash/file/write = prompt), permission
  modes including a classifier-driven auto mode, and `/rewind` checkpoints retaining the 100 most
  recent snapshots.
- **Codex:** OS-enforced sandbox plus `sandbox_mode`/`approval_policy` (`read-only`, `on-request`),
  network off by default. The desktop app previews documents, slides, spreadsheets and PDFs inline;
  `.tex` + PDF preview **keeps the last successful PDF when compilation fails**; supports annotations
  on previews; exposes the app-server protocol for embedding.
- **Antigravity:** agent manager side panel, `/diff` viewer, Ctrl+R artifact review, `auto` mode.
- **Cursor / Warp:** Cursor pages are client-rendered and unreadable; Warp comparison is effectively
  unsupported in this pass.

## 2. Mapping to AXION

| AXION surface | Pattern to adopt | Source |
| --- | --- | --- |
| Permissions | Regex-scoped allow/ask/deny + explicit modes; never auto-approve silently | Zed, Claude Code |
| Checkpoints | Bounded rewind with visible restore; keep the last successful state | Claude Code, Codex |
| Previews | Keep the last successful PDF/preview when compilation fails | Codex desktop |
| Artifacts | Inline review, annotations, diff viewer, `/diff`-style action | Codex, Antigravity |
| Agent teams | Side-panel agent manager with status and takeover | Antigravity |
| Degradation | Persistent banner with what failed, what runs instead, retry | seed §6.9 |
| Connection Center | Per-level badge, last verified, health, diagnostics, "try next" | seed §6.8 |

The existing local UI already has Home, Workbench, Mission Control, Settings, and Onboarding views;
the gap is the work surface (browser/emulator/files/diffs) and the approval/connection/degradation
states, not the shell.

## 3. Adopt / reject

- **Adopt:** scoped tool permissions, explicit permission modes, bounded rewind, keep-last-successful
  preview, artifact review, side-panel agent manager.
- **Adopt-with-work:** classifier-driven auto mode only with a visible audit trail and a kill switch;
  annotations on previews.
- **Reject:** unlimited checkpoint history; silent auto-approval; modal approval walls without
  context.

## 4. Risks and open questions

- No usability testing yet; the nine-theme and 11-locale surface increases QA cost.
- Cursor/Warp evidence is missing; do not claim competitive parity from this finding.
- The wireframes required at G1 are not yet authored.

## 5. References

- Zed tool permissions: https://zed.dev/docs/ai/tool-permissions.md
- Claude Code permissions: https://code.claude.com/docs/en/permissions.md
- Claude Code checkpoints: https://code.claude.com/docs/en/checkpointing
- Codex approvals/security: https://learn.chatgpt.com/docs/agent-approvals-security.md
- Codex artifacts viewer: https://learn.chatgpt.com/docs/artifacts-viewer.md
- Codex app-server: https://learn.chatgpt.com/docs/app-server.md
- Antigravity: https://antigravity.google/docs/getting-started
- Cursor: https://docs.cursor.com/en/agent/overview (unreadable body)
- Prior inputs: `docs/research/01`, `docs/research/04` (2026-11-30); local `ui/`.

## 6. Acceptance bar

Wireframes and high-fidelity prototypes at G1 will close this area; no UX claim is made yet.
