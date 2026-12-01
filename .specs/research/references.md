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
| REF-010 | [aaif-goose/goose](https://github.com/aaif-goose/goose) | R1 | Apache-2.0 (verify) | study | Agent loop and ACP hosting; the Rust component library is now `oi-kit` (alpha). Formerly block/goose. |
| REF-011 | [cline/cline](https://github.com/cline/cline) | R1 | verify (Apache-2.0 expected) | study | Plan/act separation, approvals, checkpoints. |
| REF-012 | [All-Hands-AI/OpenHands](https://github.com/All-Hands-AI/OpenHands) | R1, R9 | verify (MIT expected) | study | Sandboxed execution, event stream, browser agent. |
| REF-013 | [google-gemini/gemini-cli](https://github.com/google-gemini/gemini-cli) | R1, R3 | verify (Apache-2.0 expected) | study | **Consumer login ended 2026-06-18**; use API-key/ACP paths, not consumer credentials. |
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

## D. Confirmed in the 2026-12-01 research batch

Versions and licenses below were read from crates.io metadata, repository LICENSE files, or official
release pages on 2026-12-01. "verify" means the source did not clearly state a usable SPDX license.

| ID | Project | Version / pin | License | Used by | Notes |
| --- | --- | --- | --- | --- | --- |
| REF-070 | MCP specification | 2026-07-28 | MIT (spec repo, verify) | R4 | Stateless protocol; tools/transports. |
| REF-071 | rmcp (modelcontextprotocol/rust-sdk) | 3.12.0 (2026-11-26), MSRV 1.88 | Apache-2.0 | R4 | MCP client/server SDK; 2026-07-28 + 2025-11-25. |
| REF-072 | Agent Client Protocol | v1 stable | **verify** | R4 | `agent-client-protocol` Rust crate 1.0. |
| REF-073 | Slint | 1.19.1 | GPL-3.0-only OR Royalty-free-2.0 OR Software-3.0 | R5 | ADR-0001; attribution required. |
| REF-074 | chromiumoxide | 0.9.1 (2026-02-25) | MIT OR Apache-2.0 | R6 | CDP client. |
| REF-075 | Playwright MCP | 0.0.86 | Apache-2.0 | R6 | Tool-surface reference. |
| REF-076 | wry | 0.58.2 (2026-11-26) | Apache-2.0 OR MIT | R6 | Fallback native webview. |
| REF-077 | Servo | 0.8.0 | MPL-2.0 | R6 | **READ-ONLY**; no CDP parity. |
| REF-078 | CEF | untagged master | BSD-3-Clause text; GitHub NOASSERTION | R6 | **READ-ONLY**; rejected as dependency. |
| REF-079 | scrcpy | 5.0.1 | Apache-2.0 | R7 | Android frame/input fallback. |
| REF-080 | Maestro | 2.13.0 | Apache-2.0 | R7 | Optional test framework. |
| REF-081 | Appium | 4.0.2 | Apache-2.0 | R7 | Optional test framework. |
| REF-082 | Chrome for Testing | 158.0.8127.88 | Chromium BSD-3-Clause; redistribution **verify** | R6 | Managed browser artifact. |
| REF-083 | rust_xlsxwriter | 0.105.0 | MIT OR Apache-2.0 | R11 | New workbooks only. |
| REF-084 | calamine | 0.39.0 | MIT | R11 | XLSX reader. |
| REF-085 | docx-rs | 0.4.22 | MIT | R11 | DOCX read/write. |
| REF-086 | lopdf | 0.47.0 | MIT | R11 | Structural PDF. |
| REF-087 | pdfium-render / PDFium | 0.9.6 / native | MIT OR Apache-2.0 / BSD-3-Clause | R11 | Form fill; ship binary. |
| REF-088 | typst | 0.15.1 | Apache-2.0 | R11 | Compilation + bibliography. |
| REF-089 | tectonic | 0.17.0 | MIT | R11 | Downloads support files; offline risk. |
| REF-090 | tree-sitter | 0.27.2 upstream (repo 0.25) | MIT | R12 | Incremental parsing. |
| REF-091 | rust-analyzer internals (`ra_ap_*`) | 0.0.369 | MIT OR Apache-2.0 | R12 | 0.x; avoid linking. |
| REF-092 | LiteLLM | current | MIT (core) + separate enterprise | R14 | Design reference. |
| REF-093 | one-api | current | MIT | R14 | Relay design reference. |
| REF-094 | browserless | current | SSPL-1.0 OR commercial | R14 | **REJECT** as dependency. |
| REF-095 | IronCalc | 0.9.1 | Apache-2.0 (verify; crates.io blank) | R11 | In-process recalculation fallback. |
| REF-096 | Microsoft Copilot SDK | v2 GA | MIT | R3 | Rust crate; in-process runtime has no sandbox. |
| REF-097 | facebook/idb | 1.8.0 (2026-11-30) | MIT | R8 | Remote simulator control; optional. |
| REF-098 | cameroncooke/AXe | 2.2.0 (2026-11-25) | **GPL-3.0** | R8 | **READ-ONLY / never bundle**; user-installed only. |
| REF-099 | cameroncooke/XcodeBuildMCP | 2.7.1 (2026-09-23) | MIT | R8 | MCP surface for build/simctl. |
| REF-100 | mobile-next/mobile-mcp | main 2026-11-30 (tag verify) | Apache-2.0 | R8 | iOS-on-Linux claim contradicts Xcode requirement. |
| REF-101 | redb | 5.0.0 upstream (2026-11-18); repo pins 2.6.4 | MIT OR Apache-2.0 | R10 | Major key-encoding changes; upgrade plan required. |
| REF-102 | tantivy | 0.27.0 (2026-10-17) | MIT | R10 | Lexical FTS; 100k latency unproven. |
| REF-103 | Kimi API docs | current | docs | R03a | platform.kimi.ai endpoints/models/errors/limits. |
| REF-104 | Kimi Code CLI/ACP docs | current | docs | R03a | `kimi login`, `kimi acp`, `kimi -p`, `kimi web`. |
| REF-105 | Kimi OpenPlatform ToS | 2026-12-01 | terms | R03a | 3.4(9) extraction restriction. |
| REF-106 | Z.ai API docs | current | docs | R03a | Standard/Coding Plan endpoints, models, errors. |
| REF-107 | Z.ai Terms of Use | 2026-12-01 | terms | R03a | Automated access/third-party software prohibited. |
| REF-108 | Antigravity ACP/headless docs | current | docs | R03a | `agy acp`, `agy -p`, auth methods. |
| REF-109 | Antigravity Terms | 2026-12-01 | terms | R03a | ACP/headless allowed; token extraction prohibited. |
| REF-110 | cheaper-inference/OmniRoute @ `cc595e50e1186e5024cd33fe43d7a7ef8b4375dd` | 2026-12-01 | MIT | R03b | Read-only reference analysis; no code copied. |


## E. Registry rules

1. One row per repository; one row per official-docs source.
2. Record `git rev-parse HEAD` at clone time, never a branch name.
3. Confirm the SPDX identifier from `LICENSE`; if ambiguous, mark **READ-ONLY** until resolved.
4. Mark the row `consolidated` when the finding file cites it and no further reading is needed.
5. A finding citing a reference absent from this table is invalid.
