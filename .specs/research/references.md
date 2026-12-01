# Reference Registry

Every repository and documentation source consulted in Phase 0, with the pin used. Rows marked
**planned** have not been cloned yet; rows marked **READ-ONLY** may be studied but never copied
(copyleft / source-available / unlicensed). Licenses are as declared by the project at the
recorded revision and must be confirmed from `LICENSE` at clone time (assumption A-012).

Local clones live in `.references/<owner>__<repo>/` (git-ignored). Access date format: ISO 8601.

## A. Pinned clones (prior research, 2026-11-30)

| ID | Project | Pin (commit) | License | Mode | Used by | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| REF-001 | [openai/codex](https://github.com/openai/codex) | `ae78265f08244e7543e783f217a8b07102653208` | Apache-2.0 | study | R1, R3, R9 | App Server lifecycle, permissions, sandbox code. |
| REF-002 | [anomalyco/opencode](https://github.com/anomalyco/opencode) | `88b03b914af94d951336b98446011de893892b75` | MIT | study | R1 | Sub-agent permission/session relation, compaction budget. |
| REF-003 | [Aider-AI/aider](https://github.com/Aider-AI/aider) | `5dc9490bb35f9729ef2c95d00a19ccd30c26339c` | Apache-2.0 | study | R1, R12 | Repo map ranking under token budget. |

## B. Planned clones

Batch A (foundations and connectivity):

| ID | Project | Area | Expected license | Mode | Read scope |
| --- | --- | --- | --- | --- | --- |
| REF-010 | [block/goose](https://github.com/block/goose) | R1 | verify (Apache-2.0 expected) | study | Agent loop, extensions, MCP usage, session store. |
| REF-011 | [cline/cline](https://github.com/cline/cline) | R1 | verify (Apache-2.0 expected) | study | Plan/act separation, approvals, checkpoints. |
| REF-012 | [All-Hands-AI/OpenHands](https://github.com/All-Hands-AI/OpenHands) | R1, R9 | verify (MIT expected) | study | Sandboxed execution, event stream, browser agent. |
| REF-013 | [google-gemini/gemini-cli](https://github.com/google-gemini/gemini-cli) | R1, R3 | verify (Apache-2.0 expected) | study | OAuth creds path, subprocess/stream-json, tool loop. |
| REF-014 | [zed-industries/zed](https://github.com/zed-industries/zed) | R1, R13 | GPL-3.0 expected | **READ-ONLY** | Agent panel UX, LSP client architecture. |
| REF-015 | [anthropics/claude-code](https://github.com/anthropics/claude-code) | R3 | source-available / proprietary | **READ-ONLY** | Docs, issue tracker, CLI surface; no code copying. |
| REF-016 | [charmbracelet/crush](https://github.com/charmbracelet/crush) | R3 | verify | study | Provider auth paths, TUI agent loop. |
| REF-017 | [microsoft/vscode-copilot-chat](https://github.com/microsoft/vscode-copilot-chat) | R3 | verify (MIT expected) | study | Copilot auth and chat transport. |
| REF-018 | [modelcontextprotocol/modelcontextprotocol](https://github.com/modelcontextprotocol/modelcontextprotocol) | R4 | verify (MIT expected) | study | Specification revisions, transports, annotations. |
| REF-019 | [modelcontextprotocol/rust-sdk](https://github.com/modelcontextprotocol/rust-sdk) | R4 | verify | study | `rmcp` crate API and maturity. |
| REF-020 | [agentclientprotocol](https://agentclientprotocol.com/) | R4 | docs | study | ACP v1 session/permission model and Rust crate. |
| REF-021 | [agentskills.io](https://agentskills.io/specification) | R4 | docs | study | Skill folder layout and trust rules. |

Batch B (surfaces and safety):

| ID | Project | Area | Expected license | Mode | Read scope |
| --- | --- | --- | --- | --- | --- |
| REF-030 | [slint-ui/slint](https://github.com/slint-ui/slint) | R5 | GPL-3.0 / royalty-free / commercial | **READ-ONLY code; docs/crates.io use** | Threading, list view, testing, licensing terms. |
| REF-031 | [mattsse/chromiumoxide](https://github.com/mattsse/chromiumoxide) | R6 | verify (MIT/Apache-2.0 expected) | study | CDP client, screencast, input domains. |
| REF-032 | [microsoft/playwright-mcp](https://github.com/microsoft/playwright-mcp) | R6 | verify (Apache-2.0 expected) | study | Tool surface and accessibility snapshots. |
| REF-033 | [browser-use/browser-use](https://github.com/browser-use/browser-use) | R6 | verify (MIT expected) | study | Agent-browser loop and extraction. |
| REF-034 | [browserbase/stagehand](https://github.com/browserbase/stagehand) | R6 | verify | study | DOM/act/observe abstractions. |
| REF-035 | [tauri-apps/wry](https://github.com/tauri-apps/wry) | R6 | verify (Apache-2.0/MIT expected) | study | Native webview alternative. |
| REF-036 | [servo/servo](https://github.com/servo/servo) | R6 | MPL-2.0 | **READ-ONLY** | Engine alternative; embedding feasibility. |
| REF-037 | [Genymobile/scrcpy](https://github.com/Genymobile/scrcpy) | R7 | Apache-2.0 | study | Frame/input path, device control. |
| REF-038 | [mobile-dev-inc/maestro](https://github.com/mobile-dev-inc/maestro) | R7 | verify | study | Flow testing and UI inspection. |
| REF-039 | [appium/appium](https://github.com/appium/appium) | R7 | Apache-2.0 | study | Device automation model. |
| REF-040 | [cberner/redb](https://github.com/cberner/redb) | R10 | verify (MIT/Apache-2.0 expected) | study | Transactions, durability, savepoints. |
| REF-041 | [tantivy-search/tantivy](https://github.com/tantivy-search/tantivy) | R10 | verify (MIT expected) | study | Full-text index design and latency. |
| REF-042 | [OWASP LLM Top 10](https://owasp.org/www-project-top-10-for-large-language-model-applications/) | R9 | docs | study | Prompt-injection and exfiltration defenses. |

Batch C (platforms, content, shims):

| ID | Project | Area | Expected license | Mode | Read scope |
| --- | --- | --- | --- | --- | --- |
| REF-050 | [facebook/idb](https://github.com/facebook/idb) | R8 | verify | study | Simulator frame access and input injection. |
| REF-051 | [cameroncooke/XcodeBuildMCP](https://github.com/cameroncooke/XcodeBuildMCP) | R8 | verify (MIT expected) | study | Build/simctl automation surface. |
| REF-052 | [rust_xlsxwriter](https://docs.rs/rust_xlsxwriter/latest/rust_xlsxwriter/) | R11 | verify (MIT/Apache-2.0) | crate | Formulas, charts, round-trip limits. |
| REF-053 | [calamine](https://docs.rs/calamine/latest/calamine/) | R11 | verify (MIT) | crate | XLSX reading. |
| REF-054 | [docx-rs](https://github.com/cstkingkey/docx-rs) | R11 | verify | study | DOCX generation. |
| REF-055 | [lopdf](https://github.com/J-F-Liu/lopdf) | R11 | verify | study | PDF manipulation. |
| REF-056 | [pdfium-render](https://github.com/ajrcarey/pdfium-render) | R11 | verify | study | PDF render/extract. |
| REF-057 | [typst/typst](https://github.com/typst/typst) | R11 | verify (Apache-2.0) | study | In-process compilation, bibliography. |
| REF-058 | [tectonic-typesetting/tectonic](https://github.com/tectonic-typesetting/tectonic) | R11 | verify | study | Managed LaTeX distribution. |
| REF-059 | [pandoc](https://pandoc.org/MANUAL.html) | R11 | GPL-2.0 | **READ-ONLY / CLI only** | Structured-document conversion. |
| REF-060 | [tree-sitter/tree-sitter](https://github.com/tree-sitter/tree-sitter) | R12 | verify (MIT) | study | Parsing and queries. |
| REF-061 | [rust-lang/rust-analyzer](https://github.com/rust-lang/rust-analyzer) | R12 | verify (MIT/Apache-2.0) | study | LSP client behavior. |
| REF-062 | [joernio/joern](https://github.com/joernio/joern) | R12 | Apache-2.0 | study | Code property graph queries. |
| REF-063 | [BerriAI/litellm](https://github.com/BerriAI/litellm) | R14 | verify (MIT expected) | study | Multi-provider translation and fallbacks. |
| REF-064 | [songquanpeng/one-api](https://github.com/songquanpeng/one-api) | R14 | verify (MIT expected) | study | Relay/format conversion design. |
| REF-065 | [browserless](https://docs.browserless.io/) | R14 | SSPL / commercial | **READ-ONLY** | Session and CDP proxying; license limits. |

## C. Primary documentation sources

Access-dated when read; re-verify before G0.

| Source | Area | Access date | Status |
| --- | --- | --- | --- |
| OpenAI API docs (Chat Completions, Responses, tools, streaming, rate limits) | R2 | 2026-11-30 (prior) | refresh |
| OpenAI SIWC docs and Codex app-server | R3 | 2026-11-30 (prior) | refresh |
| Anthropic Messages API and OAuth/Claude Code docs | R2, R3 | 2026-11-30 (prior) | refresh |
| Google Gemini API and Gemini CLI auth docs | R2, R3 | 2026-11-30 (prior) | refresh |
| GitHub Copilot SDK/auth docs; Microsoft Entra/Graph docs | R3 | 2026-11-30 (prior) | refresh |
| Ollama OpenAI compatibility | R2 | 2026-11-30 (prior) | refresh |
| OpenRouter provider routing docs | R2, R14 | 2026-11-30 (prior) | refresh |
| Slint documentation and licensing pages | R5 | 2026-12-01 | pending |
| Android SDK, emulator gRPC, KVM docs | R7 | not yet | pending |
| Apple `simctl` docs | R8 | not yet | pending |
| MCP spec, ACP spec, Agent Skills spec | R4 | 2026-11-30 (prior) | refresh |
| OWASP LLM Top 10 | R9 | not yet | pending |
| redb docs; tantivy docs | R10 | not yet | pending |

## D. Registry rules

1. One row per repository; one row per official-docs source.
2. Record `git rev-parse HEAD` at clone time, never a branch name.
3. Confirm the SPDX identifier from `LICENSE`; if ambiguous, mark **READ-ONLY** until resolved.
4. Mark the row `consolidated` when the finding file cites it and no further reading is needed.
5. A finding citing a reference absent from this table is invalid.
