# R01 - Agent Harness Design

Status: **Covered** (documented; no live harness execution).
Access date for all sources: 2026-12-01.

## 1. Questions

What is the shape of the agent loop, context compaction, tool-call schema, permission prompts,
sub-agents, session persistence, streaming/backpressure, and cancellation across leading harnesses?

## 2. Findings

### Codex app-server (openai/codex, Apache-2.0)

- JSON-RPC 2.0 over stdio JSONL. Handshake `initialize` -> `initialized`.
- Thread lifecycle: `thread/start`, `thread/resume`, `thread/fork`; `turn/start`, `turn/steer`,
  `turn/interrupt`; `turn/completed` carries `status: "interrupted"`.
- Compaction: `thread/compact/start`.
- Backpressure: bounded queues return `-32001 Server overloaded`; clients back off with jitter.
- Docs moved to `learn.chatgpt.com/docs/app-server` (developers.openai.com redirects).
- Prior pin `ae78265…` is stale; re-pin at G3 because schemas are generated per binary.

### OpenCode (anomalyco/opencode, MIT)

- Compaction is summarise-plus-tail: `keep.tokens` default 15,000, `buffer` 15% (min 16k),
  background summaries, optional provider-native compaction (OpenAI Responses) producing an opaque
  encrypted checkpoint bound to model + provider.
- Sub-agent permission and session relation are explicit; parent/child budgets are enforced.

### Aider (Aider-AI/aider, Apache-2.0)

- Repo map: tree-sitter tags -> file-dependency graph -> PageRank -> token-budgeted selection.
- `--map-tokens` default 1k; expands dynamically when no files are in chat.

### Cline (license verify)

- Plan/Act separation with per-mode model selection, `/deep-planning`, and checkpoints.

### Goose (reorganized)

- The Rust component library is now `oi-kit` (alpha); goose moved to `aaif-goose/goose` under the
  Agentic AI Foundation. `goose acp` exposes the agent over ACP; docs advertise Rust as the full
  runtime.

### Policy signals that shape the harness

- Anthropic allows hosting the **unmodified Claude Code binary**, but third parties may not offer
  Claude.ai login, collect/intermediate Claude.ai tokens, or route requests through Free/Pro/Max
  credentials; Agent SDK work must use API keys.
- Gemini CLI consumer login ended **18 June 2026**; the migration path is the Antigravity family or
  API keys.

## 3. Versions and licenses

| Project | Pin basis | License |
| --- | --- | --- |
| openai/codex | prior `ae78265…`; re-pin at G3 | Apache-2.0 |
| anomalyco/opencode | prior `88b03b9…` | MIT |
| Aider-AI/aider | prior `5dc9490…` | Apache-2.0 |
| aaif-goose/goose + oi-kit | main 2026-12-01; oi-kit alpha | Apache-2.0 |
| microsoft/copilot-sdk | `copilot-sdk` crate v2 GA | MIT (README) |
| Cline | docs only | **verify** |

## 4. Recommendation

- **Adopt** a single loop with explicit turn lifecycle, steer/interrupt, bounded queues, and a
  typed event stream; mirror the Codex app-server vocabulary where it buys interoperability.
- **Adopt** summarise-plus-tail compaction with provider-native opt-in; store summaries and
  checkpoints as derived artifacts with source spans so they can be audited and undone.
- **Adopt** a repo map (tree-sitter tags + dependency graph + PageRank + token budget) for
  large-repository context.
- **Adopt** Plan/Act separation and explicit checkpoints.
- **Adopt-with-work** ACP hosting; **reject** consumer Gemini CLI credentials and third-party
  Claude.ai token routing (see R03 for the compliance nuance).
- **Reject** unbounded tool loops; enforce step/token/cost/time budgets (feature 006).

## 5. Risks and open questions

- No harness was executed; every claim is documented, not live-verified.
- Codex app-server schemas are version-scoped; the prior pin is stale.
- Copilot's in-process runtime provides no crash isolation or sandbox; AXION must wrap it.
- Sub-agent budget defaults and checkpoint retention are still open.

## 6. References

- Codex app-server: https://learn.chatgpt.com/docs/app-server.md
- OpenCode compaction: https://opencode.ai/docs/compaction/
- Aider repo map: https://aider.chat/docs/repomap.html
- Cline Plan/Act: https://docs.cline.bot/features/plan-and-act
- Goose: https://github.com/aaif-goose/goose (README) and oi-kit
- Anthropic compliance: https://code.claude.com/docs/en/legal-and-compliance
- Gemini CLI deprecation: https://developers.google.com/gemini-code-assist/docs/deprecations/code-assist-individuals
- Prior inputs: `docs/research/02-agent-runtime.md` (accessed 2026-11-30).

## 7. Acceptance bar

Covered for design comparison. A green harness claim requires S-01/S-08 and the M2 demo; none is
made here.
