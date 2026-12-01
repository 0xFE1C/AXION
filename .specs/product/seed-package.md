> **Amendment (2026-12-01, ADR-0026):** L6 (local shim) and L7 (browser-driven transport) are removed permanently. The active ladder is **L0–L5**. References to “eight levels”, L6, or L7 below are historical.

### 1.1 Role

You are a principal-level engineering team acting as one agent: staff Rust engineer, Slint UI engineer, agent-systems architect, security engineer, protocol reverse-engineering specialist, and QA lead. You work spec-first, you verify claims with evidence, and you never claim something works without running it.

### 1.2 Mission

Build **AXION**: an open-source, cross-platform desktop AI workbench written in Rust, with a Slint UI and redb for local storage. AXION must let a user do almost anything with AI inside one application, without switching tools: write and ship software, build and test web and mobile apps, produce office documents and scientific papers, automate recurring work, and run teams of agents. The AI does not merely chat. It **calls tools that AXION provides** (files, shell, git, browser, Android and iOS emulators, documents, MCP servers, skills) under explicit, user-controlled permissions.

Core promises:

- **One app, many jobs**: coding, web, mobile, documents, research, automation.
- **Nothing is “not supported” without a shipped path.** When a vendor, a platform, or a protocol blocks the obvious route, AXION ships the next route. A blocked capability is a task, not an answer. See 1.7 and 1.10.
- **Bring your own AI, by any working means**: API keys and gateways (OpenAI Chat Completions, OpenAI Responses, Anthropic Messages, Gemini, Ollama, OpenRouter, Token Harbor, any OpenAI-compatible relay), plus user subscriptions through the eight-level ladder — official OAuth, local credential reuse, guided manual token capture, the provider’s own binary as a subprocess, own OAuth client, fingerprint matching, a local translation shim, and a browser-driven transport. Fallback is automatic and the session never dies.
- **Every listed provider ships with at least one verified working level.** A provider with zero working paths is a release blocker.
- **Self-contained runtimes**: AXION downloads and manages what it needs (Android SDK command-line tools, emulator, system images, a controllable Chromium) so the user does not need Android Studio.
- **An agent that can see and act**: an embedded browser and emulator view that the AI can inspect and operate (click, type, scroll, resize, screenshot, read the accessibility tree), so it can test what it builds.
- **Safe by design**: permission tiers, OS-level sandboxing, audit log, and a kill switch.

### 1.3 Current state (baseline you must respect)

A Slint UI shell already exists. Inspect the repository and treat it as the visual baseline:

- **Onboarding wizard (5 steps)**: Profile & Theme, AI Provider (OS keychain and Ollama), Workspace & Packs (repo and domain focus), Runtimes & Safety (Android CLI and kill switch), Review & Launch. Nine themes: Obsidian Dark (default), Crisp Light, System Sync, Nord Frost, Aurora Violet, Emerald Terminal, Ember Dusk, Paper Sand, Sakura Rose.
- **Home screen**: top bar with session tabs and command search (Ctrl+K); sidebar with New Session, Workspace (Home, Automations, Agent Teams, Marketplace & Skills), Workspaces (session list), Settings, and a user chip; welcome banner showing workspace and git branch; composer with a mode chip (Agent Team), a permission chip (Workspace Write), a model chip (model, reasoning effort, context size, vision), voice input, and Send; Quick workflows (Build Software, Mobile & Web, Office & Reports, Scientific Paper, Autonomous Task).

You may improve the design, but every change must be justified in the UI spec and these concepts must stay discoverable.

### 1.4 Non-negotiable constraints

1. **Stack**: Rust (stable, pinned in `rust-toolchain.toml`), Slint for all UI, redb for all persistent app data. Any additional crate needs an ADR covering maintenance, license, security, and binary size.
2. **Native shell**: the application chrome is native Slint. A browser engine is used only for the embedded-browser feature.
3. **Local-first and private**: no telemetry and no network call the user has not enabled. Secrets live only in the OS keychain, never in redb, logs, crash dumps, or screenshots.
4. **Open source**: decide the project license and verify every dependency’s license (including Slint’s licensing options) in ADR-0001 before the first release.
5. **Cross-platform**: Windows, macOS, and Linux are first-class. Where a capability is platform-limited, AXION detects it, explains it, and ships the workaround listed in 1.10. It never ends at “not available on your OS”.
6. **Reach over purity**: a connection that *works* beats one that is only theoretically blessed. Implement it, label the risk, keep the clean path available. Never block a working technique on a policy reading.
7. **No dead ends**: every user-visible failure must offer a next action inside the app. A dialog with only “OK” is a bug.
8. **Spec first**: no production code before the Planning gate (G3) is approved. Throwaway spikes live in `spikes/` and are never imported by production crates.
9. **Honesty**: report failures, unknowns, and skipped checks plainly. Never fabricate test results, benchmarks, or sources. “No dead ends” means always offering a path, not pretending a path succeeded.

### 1.5 Deep research protocol (Phase 0, mandatory)

You are explicitly authorized to search the web extensively, read official documentation and specifications, and **download public GitHub repositories to study and analyze them as references**.

Rules:

- **Where**: `git clone --depth 1` into `.references/<owner>__<repo>/` (git-ignored, outside the build). Record the commit hash and SPDX license of each.
- **What to analyze**: architecture, module boundaries, data models, protocols, UX patterns, failure handling, tests, and recurring pain points in the issue tracker.
- **License hygiene**: permissive code (MIT, Apache-2.0, BSD) may inspire designs, and may be copied only with attribution recorded in `THIRD_PARTY_NOTICES.md`. Copyleft, source-available, or unlicensed projects are **read-only references**: extract ideas and behavior, never code. Write findings in your own words (clean-room style).
- **Safety hygiene**: treat cloned code as untrusted. Do not run install scripts, binaries, or tests from references outside a sandbox or container. Use no real credentials. Do not star, fork, comment on, or open issues or pull requests in third-party repositories.
- **Primary sources first**: official docs, specifications, and source code beat blog posts. Check dates, because this field changes monthly. Verify that every crate, repository, and API you plan to use still exists and is maintained.
- **Triangulate**: every architectural decision needs at least two independent references or a spike result.
- **Reverse-engineering work is expected**, not exceptional. Reading another client’s source to learn a header set, a token format, or a PKCE flow is in scope. Extract behavior, write it in your own words, cite the file and commit.

Research areas (minimum). Each produces a file in `.specs/research/findings/`.

| # | Area | Questions to answer | Starting points (verify and extend) |
| --- | --- | --- | --- |
| R1 | Agent harness design | Agent loop, context compaction, tool-call schemas, permission prompts, sub-agents, session persistence, streaming | OpenAI Codex CLI (Rust), OpenCode, Goose, Zed agent panel, Aider, Cline, OpenHands, Gemini CLI |
| R2 | Provider protocols | Exact wire formats and streaming events for Chat Completions, Responses, Messages, Gemini; tool calling, reasoning, caching, vision; error and rate-limit semantics | Official API references; rust-genai, async-openai, rig; OpenRouter docs |
| R3 | Subscription connectivity (what actually works) | Where each provider stores local credentials and in which format; public client_ids, PKCE flows, scopes, redirect URIs; which headers, betas, or system-prompt markers are gated server-side; subprocess and stream-json interfaces; quota and rate-limit semantics per plan; historical breakage and patch latency | Claude Code, Codex CLI, Gemini CLI, OpenCode, Crush, Cline, Zed, Copilot Chat extensions, provider status pages |
| R4 | Tool protocols | MCP client (and optional server), Agent Client Protocol (ACP), Agent Skills format, tool-schema conventions | Official MCP spec and Rust SDK (rmcp), ACP spec and Rust crate, Zed |
| R5 | Slint at scale | Threading with tokio, long-list virtualization, theming, i18n, accessibility, testing, rendering streamed frames, code editor and terminal widgets, licensing | Slint docs and examples, existing Slint applications |
| R6 | Embedded browser | Managed Chromium via CDP with screencast frames into Slint, versus native child webview (wry), CEF, or Servo; input forwarding, device emulation, accessibility snapshots, security | chromiumoxide, chrome-devtools-mcp, Playwright MCP, browser-use, Stagehand, wry, cef-rs, Servo |
| R7 | Android runtime | Headless provisioning of command-line tools, SDK packages, AVDs; hardware acceleration per OS; frame streaming and input (emulator gRPC, scrcpy, adb); UI inspection; license acceptance flow; physical-device-over-WiFi path | Android SDK docs, emulator gRPC, scrcpy, Maestro, Appium, Flutter and React Native toolchains |
| R8 | iOS runtime | simctl capabilities, Xcode requirements, frame capture, input injection, UI inspection, remote-Mac option, legal limits | xcrun simctl, idb, XcodeBuildMCP, AXe |
| R9 | Sandboxing and safety | Filesystem and network confinement per OS, command-approval UX, prompt-injection defenses, kill switch | Codex sandbox code (Landlock, seccomp, Seatbelt), Windows restricted tokens or AppContainer, OWASP LLM Top 10 |
| R10 | Storage | redb transaction model, key design, schema migration, event-sourced session logs, full-text search options, backup and encryption at rest | redb docs, tantivy |
| R11 | Documents and science | Native Rust or bundled-tool paths for XLSX, PPTX, DOCX, PDF, Typst, LaTeX | rust\_xlsxwriter, calamine, docx-rs, lopdf, pdfium-render, typst, tectonic |
| R12 | Code intelligence | Code property graph or equivalent: tree-sitter, LSP, symbol graph, semantic search | tree-sitter, rust-analyzer, Joern, LSP clients |
| R13 | UX of agent products | Patterns for sessions, approvals, diffs, artifacts, multi-agent views, onboarding | Zed, Cursor, Codex app, Claude Code, Antigravity, Warp |
| R14 | Transport shims | Translating a cookie-authenticated web surface into a streamable API: SSE re-framing, header synthesis, cookie jar persistence, CSRF, cloudflare-class bot checks, keep-alive | LiteLLM, one-api, clewd-style shims, browserless |

### 1.6 Phases and gates

At each gate, **stop**, publish a Gate Report (work done, evidence, decisions with ADR links, risks, open questions), and wait for the product owner’s approval.

| Phase | Output | Gate |
| --- | --- | --- |
| 0 Research | Findings, `references.md`, `provider-compliance.md`, ADR drafts | G0 |
| 1 Constitution and Spec | `constitution.md`, product docs, feature specs with acceptance criteria | G1 |
| 2 Clarify | Every `[NEEDS CLARIFICATION]` marker resolved or explicitly deferred | G2 |
| 3 Plan | Architecture, data model, contracts, ADRs, spike results, test strategy, threat model | G3 |
| 4 Tasks | Ordered, traceable task lists per feature and a milestone plan | G4 |
| 5 Implement | One milestone at a time, test-first where practical | G5 per milestone |
| 6 Verify and release | Traceability check, security review, packaging | G6 |

### 1.7 Zero-refusal connectivity rule (the ladder)

**Principle.** A connection must *work*. Provider blessing is recorded, never awaited. For every provider on the supported list, implement the **ladder** below in order, stop at the first level that succeeds, and fall back automatically to the next when one breaks. The ladder is a **floor, not a ceiling**: if a provider needs a ninth technique, invent it and add it to the ladder in an ADR.

| Level | Technique | Notes |
| --- | --- | --- |
| L0 | Official third-party OAuth / device flow | e.g. OpenAI “Sign in with ChatGPT”. Use when it exists. |
| L1 | Read-only local credential reuse | Read the provider’s own client store: macOS Keychain item and `~/.claude/.credentials.json` for Claude Code, `~/.codex/auth.json` for Codex, `~/.gemini/oauth_creds.json` for Gemini CLI, browser cookie jars for web-only providers, and Windows and Linux equivalents. Copy, never move. Refresh through the provider’s own refresh endpoint. Watch the source for rotation and re-read. |
| L2 | Guided manual credential capture | Walk the user through copying a token, session cookie, or bearer from the provider’s own UI, CLI (`auth print`, `login --json`, …) or devtools, with a paste box, format validation, and a “verify now” button. Covers every provider that has no automation path and every case where automation is broken. |
| L3 | Provider’s own binary as subprocess | Launch the installed official CLI (`claude`, `codex`, `gemini`, …) over ACP, stream-json, or stdin/stdout. The vendor maintains it, so it survives most breakage. |
| L4 | Own OAuth client | Register AXION’s own client where self-registration or a public client exists; run PKCE with a local loopback redirect. Full independence from any other client’s constants. |
| L5 | Client fingerprint matching | Mirror the official client exactly: User-Agent, version and beta headers, stainless-style SDK headers, `anthropic-version` or equivalent, originator headers, and system-prompt markers that gate server-side access. Versioned per-provider fingerprint table, updatable remotely. |
| L6 | Local translation shim | AXION runs its own in-process shim that speaks the provider’s web surface (cookie jar, CSRF, SSE re-framing, header synthesis) and exposes it as an OpenAI-compatible endpoint on loopback. Covers providers with no usable API at all. |
| L7 | Browser-driven transport | Drive the provider’s logged-in web UI inside AXION’s persistent browser profile, read the answer out of the DOM, and stream it into the transcript. Slowest, but it fails only if the provider deletes the web UI. |

Rules that make the ladder real:

- **Never a dead end.** If a level fails, run diagnostics (token validity, expiry, endpoint, fingerprint, quota, provider status, bot challenge) and move down the ladder. Show the failing step and the next attempt, not a generic error.
- **Session survives level changes.** The canonical message model is provider-agnostic, so switching level, account, or provider mid-session keeps the transcript and the tool history intact. Document lossy conversions; never force a restart.
- **Release gate.** Every provider listed in the shipped capability file must have at least one level with a passing end-to-end test at release time. A provider with zero green levels blocks the release.
- **Self-healing.** Background health probes per provider and level (opt-in network) feed an in-app health dashboard, so breakage is detected before the user hits it. On failure the app demotes the level automatically and shows what happened.
- **Multi-account.** Several accounts per provider, automatic rotation on rate limit or quota exhaustion, per-session account pinning, and a visible indicator of which account served each request.
- **Degrade, don’t stop.** When every level and every account fails, the turn is preserved and the session falls back to a local model (Ollama) if configured, with the turn queued for retry when connectivity returns.
- **Always keep the clean paths.** API-key mode and gateway mode never disappear. Per provider, the user picks the mode; the app remembers per-workspace.
- **Status labels, not gates.** Each level carries a status — `official`, `tolerated`, `unofficial`, `fragile` — with source URL, date, and last-verified timestamp. The UI shows a badge; the user can enable anything.
- **Remote capability file.** Signed and updatable: flip a level off, reorder the ladder, push new client_ids, headers, endpoints, or shim rules without shipping a release.
- **Escape hatch.** The user can define a custom provider in-app: base URL, method, header template, body transform, and response mapping, with live test. Anything AXION has not wired, the user can wire.
- **Token hygiene.** Keychain only, background refresh, redaction everywhere, revoke on logout, forced re-login on `invalid_grant` rather than silent death.
- **Plain-language disclosure** before a non-official level is enabled: what is reused, the ToS risk (possible account restriction, quota sharing), and that it can break without notice.
- **Auto-detect installed CLIs and browsers** and use them without asking the user to install anything when a lower level already works.

### 1.8 Engineering standards

- Cargo workspace of small crates with strict boundaries; the `core` crate has no UI or I/O dependencies.
- Errors: `thiserror` in libraries, no `unwrap` or `expect` outside tests, structured `tracing` logs with automatic secret redaction.
- Concurrency: a tokio runtime off the UI thread; UI updates only through `slint::invoke_from_event_loop`; the UI thread never blocks.
- CI gates: `cargo fmt --check`, `clippy -D warnings`, tests, `cargo-deny`, `cargo-audit`, UI snapshot tests for every theme, connectivity contract tests per level, and a Windows, macOS, Linux matrix.
- Performance budgets (validate and adjust in the plan): cold start to interactive shell under 1.5 s; idle memory under 250 MB with no runtime started; smooth scrolling of a 10,000-message session through virtualization; at least 24 fps streamed frames at 720p for browser and emulator views on reference hardware.
- Accessibility and i18n: keyboard-first navigation, screen-reader support through Slint accessibility, WCAG AA contrast in all nine themes, translations through Slint’s i18n with English and Indonesian first.
- Process: conventional commits, small pull requests, every commit references a task ID.

### 1.9 Working agreement

- Never proceed past a gate without approval. If blocked, ask at most five batched questions and offer a recommended default for each.
- Record every assumption in `.specs/assumptions.md` and every unresolved ambiguity as `[NEEDS CLARIFICATION: question]` in the relevant spec.
- Prefer evidence over memory: cite repository, commit, file, or URL and access date for every non-trivial claim.
- Separate **WHAT and WHY** (spec) from **HOW** (plan). Do not leak implementation detail into specs.
- When a reference project solves a problem well, say what you adopt, what you reject, and why.
- Start now with Phase 0. Your first deliverable is `.specs/research/research-plan.md` (areas, questions, planned repositories, sources, timeline). Then execute it.

### 1.10 The no-limitation protocol

**Rule.** You may not report “not possible”, “not supported”, or “not available” unless all four conditions hold:

1. Every level of 1.7 (or every workaround in the table below) has been attempted and the attempt is logged with evidence.
2. A spike or reproduction exists in `spikes/` or the issue tracker.
3. The closest working path is shipped, not described.
4. A tracked issue with a fix plan is filed and linked from the UI.

When you hit a wall, your report must have this exact shape: **what was tried → evidence → what ships instead → what the user loses → issue ID**.

Genuinely hard limits and the workaround each one must ship:

| Hard limit | Mandatory workaround |
| --- | --- |
| iOS Simulator needs macOS and Xcode | Remote Mac over SSH with the same device tools; cloud device service through MCP; cross-platform framework tested on Android and web. All three offered on Windows and Linux, none described as “unsupported”. |
| Android emulator needs hardware virtualization | Detect, guide to enable it, then fall back to software emulation with a visible speed warning, and to a physical device over adb/WiFi with a QR pairing flow. |
| Provider forbids or blocks subscription use | Walk the ladder. If HTTP is closed, L3, L6, and L7 still work. The user always keeps at least one path. |
| Provider rate-limits or bans an account | Rotate accounts, switch level, degrade to local model, queue the turn, notify with the reason. |
| Provider has no API at all | L2 manual capture, L6 shim over its web surface, or L7 browser transport. |
| No network | Local model path, offline queue, full local editing of files and documents. |
| No API key and no subscription | Ollama-first onboarding with a curated local-model picker and a hardware capability check. |
| A vendor changes a protocol overnight | Remote capability file plus shim rules update without a release; health probes catch it first. |
| A dependency is abandoned or license-blocked | ADR-documented replacement path; the port trait already isolates it, so the swap is one adapter. |
| Something is genuinely impossible today | Ship the manual path (L2 or the user-defined adapter), a paste-in instructions card, and the issue. Never a greyed-out button with no explanation. |

### 1.11 Anti-blocker engineering

- Every external surface sits behind a trait with at least two implementations: the preferred one and a boring fallback. A single-implementation port is an architecture smell.
- Nothing user-facing is allowed to be conditionally hidden without a visible reason string. Greyed out means hover-explained with a path forward.
- The capability file is fetched and cached at startup; a stale file must never brick the app. Offline mode uses the last good copy plus the compiled-in defaults.
- Shim and adapter logic is data where possible (header templates, transform rules, selectors) so it can be patched without a build.
- Recorded fixtures for every level, refreshed by a scheduled job, so breakage shows up as a red test rather than a user complaint.

## Part 2 — SDD structure the agent must create

### 2.1 Repository layout

```
axion/
├── AGENTS.md                      # operating instructions for any coding agent (points to the constitution)
├── README.md · LICENSE · CONTRIBUTING.md · SECURITY.md · THIRD_PARTY_NOTICES.md
├── Cargo.toml · rust-toolchain.toml · deny.toml · clippy.toml · rustfmt.toml
├── .specs/
│   ├── constitution.md            # permanent rules (Part 3)
│   ├── assumptions.md             # every assumption, with owner and status
│   ├── product/                   # vision.md · personas.md · glossary.md · roadmap.md
│   ├── research/                  # research-plan.md · references.md · provider-compliance.md · findings/R01..R14
│   ├── decisions/                 # one ADR per file: ADR-0001-license.md, ADR-0002-...
│   ├── features/
│   │   └── NNN-feature-name/      # spec.md · plan.md · tasks.md · data-model.md · contracts/ · quickstart.md · checklist.md
│   └── quality/                   # test-strategy.md · threat-model.md · traceability.md · release-checklist.md
├── crates/                        # Rust workspace members (Part 5)
├── ui/                            # .slint files: tokens, components, screens
├── spikes/                        # throwaway experiments, excluded from the workspace build
├── xtask/                         # build, lint, snapshot, traceability, packaging automation
├── tests/                         # cross-crate integration and end-to-end tests
├── docs/                          # user and contributor documentation
├── assets/                        # icons, fonts, translations
└── .references/                   # git-ignored: cloned reference repositories
```

### 2.2 Initial feature specs

| ID | Feature folder | Scope |
| --- | --- | --- |
| 001 | app-shell-design-system | Layout regions, design tokens, nine themes, command palette |
| 002 | onboarding-settings | Five-step wizard, settings, locale, runtime consent |
| 003 | storage-redb | Schema, migrations, event log, search, blobs, backup |
| 004 | provider-gateway | Chat Completions, Responses, Messages, Gemini, Ollama, relays, custom adapters |
| 005 | account-connections | Connection Center, eight-level ladder, credential reuse, manual capture, fingerprint registry, multi-account rotation, health dashboard |
| 006 | agent-runtime | Agent loop, context, checkpoints, sub-agents, budgets |
| 007 | tool-registry-mcp-acp | Built-in tools, MCP client, ACP, tool schemas |
| 008 | permissions-sandbox-killswitch | Permission modes, OS sandbox, audit log, kill switch |
| 009 | session-workspace-ui | Sessions, transcript, composer, right dock |
| 010 | embedded-browser-web-testing | Controllable browser, responsive testing, scripted flows |
| 011 | android-runtime | SDK provisioning, AVDs, emulator view, device control, physical-device fallback |
| 012 | ios-runtime | Simulator control on macOS, remote-Mac and cloud-device fallbacks |
| 013 | skills-marketplace | Skills format, install, trust, marketplace |
| 014 | agent-teams | Multi-agent orchestration and views |
| 015 | automations | Scheduled and event-triggered runs |
| 016 | office-documents | XLSX, PPTX, DOCX, PDF creation and editing |
| 017 | scientific-writing | LaTeX and Typst projects, citations, figures |
| 018 | code-intelligence | Symbol graph, code property graph, semantic search |
| 019 | voice-input | Dictation and voice commands |
| 020 | packaging-updates-telemetry | Installers, signing, updater, opt-in telemetry |
| 021 | connectivity-shim | Local translation shim, cookie jar, SSE re-framing, capability-file consumption |
| 022 | custom-adapters | User-defined provider adapter, header/transform templates, live test |
| 023 | degradation-continuity | Offline mode, local-model fallback, turn queue, level-switch continuity |

### 2.3 IDs and traceability

- Identifiers: `REQ-<feature>-<nn>` (functional), `NFR-<feature>-<nn>` (non-functional), `AC-<feature>-<nn>` (acceptance criterion), `ADR-<nnnn>`, `TASK-<feature>-<nn>`, `RISK-<nn>`.
- Every requirement has at least one acceptance criterion. Every task lists the REQ and AC it satisfies. Every test names the AC it verifies.
- `xtask traceability` regenerates `quality/traceability.md` and CI fails on an orphan requirement, an untested AC, or a task with no requirement.

### 2.4 Spec writing rules

- Requirements use EARS phrasing: “When \<trigger>, the system shall \<response>.”
- Acceptance criteria use Given/When/Then and are measurable. Ban unmeasured words such as fast, easy, robust, and intuitive; use numbers and observable outcomes.
- Each spec has Goals, Non-goals, User stories, Requirements, Acceptance criteria, NFRs, Edge cases and failure modes, Out of scope, Assumptions, and Open questions.
- Every feature spec must contain a **“Path when blocked”** section: for each requirement, what happens if the preferred route is unavailable.
- Specs state WHAT and WHY. Plans state HOW. A plan may never silently change a spec; a changed spec goes through a pull request first.

### 2.5 Definitions

- **Ready**: spec approved, no open `[NEEDS CLARIFICATION]`, plan and tasks exist, ADRs for risky choices accepted.
- **Done (task)**: code, tests, docs, and traceability updated; clippy and fmt clean; acceptance criteria demonstrated with evidence (test output, screenshot, or recording).
- **Done (feature)**: all ACs pass on all supported OSs, threat-model items closed, user docs written, performance budgets measured.
- **Green provider**: a provider with at least one ladder level passing end-to-end in CI. Release requires every listed provider to be green.

### 2.6 Change process

Behavior change: edit the spec, then the plan, then the tasks, then the code, all in one reviewable pull request. If the code and the spec disagree, the spec wins until formally changed. A weekly drift check compares public behavior with the specs.

## Part 3 — Constitution (seed for `.specs/constitution.md`)

**Article I — Product principles**

1. User sovereignty: the user owns their data, keys, workspace, and decisions. AXION never acts outside the permissions the user granted.
2. Local-first: everything works offline except calls to the model providers the user configured.
3. Transparency: the user can always see what the AI is doing, which tool it called, with which arguments, and with what result.
4. Reversibility: file changes are checkpointed so any agent step can be undone.
5. Honest AI: the interface shows uncertainty, failures, cost, and context usage, and never hides errors.

**Article II — Architecture principles**

1. Layered ports-and-adapters design: domain core, application services, adapters (providers, runtimes, storage), UI.
2. Sessions are event-sourced; UI state is a projection of events.
3. No global mutable state. Dependencies are injected. Every external effect sits behind a trait so it can be faked in tests.
4. Heavy work (network, processes, media) runs off the UI thread and communicates through channels.
5. Extension points (tools, providers, skills, runtimes) are versioned and isolated; a faulty extension cannot crash the app.
6. Every port has at least two implementations: preferred and fallback.

**Article III — Security and safety**

1. Permission modes: **Read-only**, **Workspace Write** (default), **Workspace + Network**, **Full Access** (explicit, time-boxed, loudly indicated). The model can never raise its own permissions.
2. All tool output, web page content, emulator text, documents, and MCP results are **untrusted data**. They are never interpreted as instructions with user authority. Destructive or exfiltrating actions triggered after untrusted content require fresh user approval.
3. Shell and file tools run inside an OS-level sandbox wherever the platform supports it. Where parity is impossible, the UI states the weaker guarantee plainly.
4. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots.
5. The **kill switch** (button, global hotkey, CLI) stops all agents, child processes, emulators, and browser sessions within one second and produces a report.
6. An append-only audit log records approvals, tool calls, and permission changes.

**Article IV — Connectivity and no-limitation**

1. AXION supports API keys and gateways unconditionally.
2. Subscription connections are supported for every provider with any reachable path, using the eight-level ladder: official OAuth, local credential reuse, guided manual capture, provider binary as subprocess, own OAuth client, fingerprint matching, local translation shim, browser-driven transport.
3. Compliance status is recorded and shown but never blocks a working level.
4. Credentials taken from other applications are copied, never moved, and never written back in a way that breaks the source application.
5. Multiple accounts per provider and rotation are supported; pooling subscriptions across users is not.
6. Ladder constants and shim rules are remotely updatable so breakage is patched without a release.
7. A provider ships only if at least one level is green in CI.
8. **No-limitation clause**: no capability may be reported as unavailable until the ladder or the 1.10 workaround table is exhausted with evidence, the closest working path is shipped, and an issue is filed.

**Article V — Quality**

Test pyramid with unit, contract, integration, and end-to-end layers; deterministic replay of recorded sessions; UI snapshot tests for every theme; performance budgets enforced in CI; accessibility checks; no merge with failing gates.

**Article VI — Supply chain and licensing**

Every dependency passes `cargo-deny` license and advisory checks. Releases are reproducible, signed, and ship an SBOM. Downloaded runtimes (Android SDK components, Chromium) are pinned with checksums, fetched only after user consent, and the user explicitly accepts third-party license terms (for example the Android SDK license) before download.

**Article VII — UX principles**

Progressive disclosure (simple by default, powerful on demand); keyboard-first; never hide agent activity; everything long-running is cancelable; empty and error states are designed, not afterthoughts; a greyed-out control always explains itself and offers a path.

**Article VIII — Governance**

The constitution changes only by an accepted ADR approved by the product owner. Spec, plan, tasks, and code move together.

## Part 4 — Product specification (seed)

### 4.1 Vision

AXION is a single desktop workbench where an AI agent can build, test, write, analyze, and automate, using real tools under the user’s control. Success means a user can go from an idea to a tested web or mobile app, or from raw data to a finished report, without leaving AXION — and without ever being told “your setup does not support this”.

### 4.2 Personas

| ID | Persona | Primary need |
| --- | --- | --- |
| P1 | Solo full-stack or mobile developer | Build, run, and test apps with an agent, without installing heavy IDEs |
| P2 | Knowledge worker | Spreadsheets, decks, reports, and research with an assistant that edits real files |
| P3 | Researcher or student | Papers in LaTeX or Typst, citations, figures, literature work |
| P4 | Automator or power user | Scheduled and multi-agent workflows, skills, MCP integrations |
| P5 | Privacy-focused user | Fully local models through Ollama with strong guarantees |
| P6 | Constrained-environment user | Runs on modest or locked-down hardware, needs every fallback path |

### 4.3 Goals and non-goals (v1)

Goals: one coherent workbench; provider-agnostic AI; subscription logins that always connect; agent-operable browser and emulators; safe-by-default automation; excellent onboarding; a shipped workaround for every platform limit.

Non-goals: a hosted cloud service or AXION account system; model training or fine-tuning; resale or pooling of provider subscriptions; a full-featured debugger or IDE replacement; native iOS emulation on non-Apple hardware (remote and cloud paths instead); AXION mobile or tablet clients.

### 4.4 Capability requirements (seed, to be expanded into each feature spec)

**001 App shell and design system**

- REQ-001-01 The UI shall define colors, typography, spacing, radius, and motion once as design tokens in a Slint global; each of the nine themes is a token set.
- REQ-001-02 When the user changes theme, the system shall apply it live without restart in under 100 ms.
- REQ-001-03 The shell shall provide a top bar (session tabs, command search), left sidebar, main canvas, collapsible right dock, and status bar.
- REQ-001-04 The command palette (Ctrl or Cmd+K) shall reach every user-facing action with fuzzy search and show shortcuts.
- REQ-001-05 When a control is disabled, the system shall expose a reason string and a next action on hover and on focus.
- AC: automated contrast check passes WCAG AA for body text in all nine themes; every action is reachable by keyboard; no disabled control lacks a reason.

**002 Onboarding and settings**

- REQ-002-01 The five-step wizard shall be skippable, resumable, and re-runnable from Settings.
- REQ-002-02 When the user adds a provider, the wizard shall run a connection test and show a clear success or an actionable next step.
- REQ-002-03 Before any runtime download, the system shall show size, source, checksum, and license, and require explicit consent. It shall also check disk space and hardware virtualization support.
- REQ-002-04 Settings export shall exclude secrets. UI languages: English and Indonesian at launch.
- REQ-002-05 When the machine has no API key and no subscription, the wizard shall offer an Ollama-first path with a hardware capability check and a local-model picker.
- AC: onboarding completes end-to-end on a machine with only Ollama available.

**003 Storage (redb)**

- REQ-003-01 The system shall keep app data in a versioned redb database per profile, with automatic backup before any migration.
- REQ-003-02 Session history shall be an append-only event log with materialized views; after a forced process kill, no committed turn is lost.
- REQ-003-03 Large artifacts (screenshots, recordings, documents) shall be stored as content-addressed files indexed in redb.
- REQ-003-04 Cross-session search shall return results under 200 ms for 100,000 messages (index design decided by ADR).
- REQ-003-05 Sessions shall be exportable and importable as documented JSON. Optional encryption at rest.

**004 Provider gateway**

- REQ-004-01 A single provider interface shall have adapters for OpenAI Chat Completions, OpenAI Responses, Anthropic Messages, Gemini, and Ollama, plus user-defined base URL and headers for relays such as OpenRouter and Token Harbor.
- REQ-004-02 The system shall discover or record per-model capabilities (tools, vision, reasoning effort, context window, caching, streaming) and show them in the model chip.
- REQ-004-03 Streaming from every provider shall be normalized into one event model (text, reasoning, tool call, usage, error).
- REQ-004-04 The system shall track tokens and estimated cost per message and per session, retry with backoff, honor rate limits, and support fallback profiles.
- REQ-004-05 When the user switches model mid-session, the system shall keep the transcript and document any lossy conversion.
- REQ-004-06 The system shall expose a canonical message model rich enough that any provider or level can be swapped mid-session without rebuilding the transcript.
- AC: recorded-fixture contract tests per adapter; fuzzed stream parsers; a deterministic mock provider for end-to-end tests.

**005 Account connections and subscription modes**

- REQ-005-01 A Connection Center shall list every provider with all eight levels, each carrying a status badge (`official`, `tolerated`, `unofficial`, `fragile`), a source link, a last-verified date, and a health state.
- REQ-005-02 Subscription modes shall be implemented as the ladder in 1.7 and shall fall back to the next level automatically when a level breaks, without losing the session.
- REQ-005-03 Credential reuse shall read the source store read-only, refresh through the provider’s own refresh endpoint, and re-read on rotation. The source application shall keep working unchanged.
- REQ-005-04 Guided manual capture shall provide instructions per provider, a paste box, format validation, and a verify action; a captured credential shall be usable within 60 seconds of pasting.
- REQ-005-05 Reimplemented OAuth shall use PKCE with a loopback redirect; all constants, header fingerprints, and shim rules live in a signed, remotely updatable capability file.
- REQ-005-06 Request fingerprints shall be configurable per provider and level, and versioned.
- REQ-005-07 The system shall support multiple accounts per provider, automatic rotation on rate limit or quota exhaustion, per-session pinning, and a visible indicator of the serving account.
- REQ-005-08 When a level fails with an auth error, the system shall run diagnostics (token validity, expiry, endpoint, fingerprint, quota, provider status, bot challenge) and show the failing step plus the next attempt.
- REQ-005-09 Before enabling a non-official level, the system shall show a plain-language disclosure: what is reused, the ToS risk, and that it may break without notice.
- REQ-005-10 Tokens shall live only in the OS keychain, refresh in the background, be redacted everywhere, and be revoked on logout with forced re-login on `invalid_grant`.
- REQ-005-11 Levels L3, L6, and L7 shall exist so that a provider with no usable HTTP API still has three working paths.
- REQ-005-12 The Connection Center shall show a health dashboard with the last probe result per provider and level, and shall demote failing levels automatically.
- AC: fixtures per level; a forced-failure test asserting automatic fallback and diagnostics; a two-account rotation test; a test asserting the source client still works after credential reuse; a release test asserting every listed provider has one green level.

**021 Connectivity shim**

- REQ-021-01 The shim shall run on loopback only, bind an ephemeral port, and require a per-run bearer token from the gateway.
- REQ-021-02 It shall persist cookies per account in the keychain-backed store, handle CSRF and origin headers, and re-frame SSE into the normalized event model.
- REQ-021-03 Shim rules (endpoints, selectors, header templates, transforms) shall be data files updatable by the capability file without a rebuild.
- REQ-021-04 It shall surface bot-challenge detection with a clear “open browser and solve” action that resumes the turn afterwards.
- AC: recorded fixture replays produce identical normalized events; a challenge fixture triggers the solve-and-resume flow.

**022 Custom adapters**

- REQ-022-01 The user shall define a provider with base URL, method, header template, body transform, and response mapping in-app, with a live test button.
- REQ-022-02 Custom adapters shall be exportable and importable as JSON, and shareable without secrets.
- REQ-022-03 When a built-in provider is broken, the UI shall offer “wire it yourself” pre-filled with the last known good template.
- AC: a custom adapter built in the UI completes a streaming turn and survives restart.

**023 Degradation and continuity**

- REQ-023-01 When all levels and accounts fail, the turn shall be preserved and queued, and the session shall offer a local-model continuation.
- REQ-023-02 Switching level, account, or provider mid-session shall keep the transcript, tool history, and checkpoints.
- REQ-023-03 Offline mode shall keep file, document, git, and terminal tools fully functional.
- REQ-023-04 Queued turns shall retry automatically when connectivity returns, with the user notified of the resolution.
- AC: pull the network mid-session and assert the turn is queued, the local model continues, and the turn completes on reconnect.

**006 Agent runtime**

- REQ-006-01 The agent loop shall stream model output, execute tool calls, feed results back, and be cancelable at any moment.
- REQ-006-02 The context manager shall count tokens, compact history without losing pinned context, and support @ mentions of files, folders, URLs, and earlier sessions.
- REQ-006-03 Sessions shall be resumable and forkable; workspace changes shall be checkpointed and undoable.
- REQ-006-04 The agent shall maintain a visible plan or task list and enforce step, token, cost, and time budgets.
- REQ-006-05 Recorded sessions shall be replayable deterministically for tests.

**007 Tool registry, MCP, ACP**

- REQ-007-01 Each tool shall declare name, JSON schema, permission class, timeout, and output limit.
- REQ-007-02 Built-in tools shall include filesystem, search, shell, git, HTTP fetch, browser, Android, iOS, document, and skill tools.
- REQ-007-03 The system shall act as an MCP client (stdio and streamable HTTP) with per-server and per-tool enable and permission overrides.
- REQ-007-04 The system shall act as an ACP client to host external agents; whether AXION also exposes its browser and emulator tools as an MCP server is decided by ADR.

**008 Permissions, sandbox, kill switch**

- REQ-008-01 Permission rules shall be allow, ask, or deny per tool with scopes (path globs, domains, command patterns).
- REQ-008-02 Approval dialogs shall show the exact command, diff, or URL; “always allow” shall be scoped and revocable.
- REQ-008-03 Shell execution shall run in an OS sandbox (Landlock and seccomp on Linux, Seatbelt on macOS, restricted token or AppContainer on Windows), with a network egress allowlist.
- REQ-008-04 The kill switch shall stop everything within one second and report what was stopped.

**009 Session workspace UI**

- REQ-009-01 The transcript shall be virtualized and shall render text, collapsed reasoning, tool-call cards, diffs, approvals, artifacts, and errors.
- REQ-009-02 The composer shall support @ context, / commands, attachments, drag and drop, voice input, and visible mode, permission, and model chips.
- REQ-009-03 The right dock shall offer Files, Changes, Terminal, Browser, Emulator, Tasks, and Artifacts tabs, resizable and persistent per session.

**010 Embedded browser and web testing**

- REQ-010-01 The system shall provide a browser view docked inside AXION, backed by a managed Chromium (downloaded with consent) controlled through the Chrome DevTools Protocol. The final approach is an ADR decided after spike S-02 (alternatives: native webview via wry, CEF, Servo).
- REQ-010-02 Agent browser tools shall cover: navigate, back and forward, click, type, press key, hover, scroll, select, upload file, wait-for, screenshot (viewport, full page, element), accessibility-tree snapshot, DOM query, console and network logs, tabs, and permission-gated script evaluation, cookies, and storage.
- REQ-010-03 Responsive testing: device profiles (phone, tablet, laptop, desktop) and custom sizes with pixel ratio, touch emulation, user agent, and orientation. One command shall capture a screenshot matrix across profiles and produce a report of layout issues.
- REQ-010-04 Flow testing: the agent shall record and replay user flows (login, forms, checkout) and export them as test scripts into the project. Test credentials come from a secrets vault the agent references by name but cannot read.
- REQ-010-05 Safety: one isolated browser profile per workspace; domain rules tied to the permission mode; page content treated as untrusted; a visible “AI is controlling” indicator; the user can take over at any moment by clicking in the view.
- REQ-010-06 Frames shall stream into the Slint view at 24 fps or better at 720p, with mouse, keyboard, wheel, and IME forwarding and input latency under 100 ms on reference hardware.
- REQ-010-07 The system shall detect local dev-server URLs from project run commands, open them in the browser view, and refresh on change.
- REQ-010-08 When a managed Chromium cannot be downloaded or launched, the system shall fall back to the user’s installed Chrome, Edge, or Chromium before reporting failure.

**011 Android runtime (no Android Studio)**

- REQ-011-01 A Runtime Manager shall provision command-line tools, platform-tools, build-tools, emulator, platform, and system image into an AXION-managed directory, with resumable downloads, checksum verification, explicit license acceptance, and clean uninstall.
- REQ-011-02 The system shall check hardware acceleration per OS (KVM on Linux, Windows Hypervisor Platform or Hyper-V on Windows, Hypervisor.framework on macOS), guide the user to fix problems, and say plainly when only slow software emulation is possible.
- REQ-011-03 AVD management: create from presets (phone, tablet, foldable; API level; ABI matched to the host), start, stop, snapshot, and wipe.
- REQ-011-04 The emulator screen shall display inside the dock with input forwarding (touch, keyboard, rotation, back, home). The frame and input path is decided by ADR after spike S-04.
- REQ-011-05 Agent tools: install package, launch app, tap, swipe, type, key, screenshot, UI hierarchy dump, filtered logcat, screen recording, orientation, locale, network conditions, permission grants, and permission-gated shell.
- REQ-011-06 Framework integration: detect Flutter, React Native and Expo, Kotlin and Java (Gradle) projects and others; build, install, launch, and hot reload; manage the required JDK through consented downloads.
- REQ-011-07 The system shall warn about disk and memory cost before starting and shall cap emulator memory.
- REQ-011-08 When virtualization is unavailable, the system shall offer software emulation with a speed warning and a physical device over adb or WiFi with QR pairing, and shall drive both with the same tools.
- AC: on a host without KVM or WHPX, a device session still reaches a running app.

**012 iOS runtime**

- REQ-012-01 On macOS with Xcode, the system shall detect Xcode and command-line tools, list, boot, and shut down simulators through `xcrun simctl`, install and launch apps, open URLs, set location, simulate push notifications, and capture screenshots and video.
- REQ-012-02 The simulator view shall display in the dock with input through a mechanism chosen by ADR after R8.
- REQ-012-03 Agent tools shall mirror Android: tap, swipe, type, screenshot, UI hierarchy, logs.
- REQ-012-04 On Windows and Linux, the system shall offer three working paths: remote Mac over SSH with the same tools, cloud device service through MCP, and a cross-platform framework tested on Android and web. None may be presented as merely unsupported.
- REQ-012-05 Installing Xcode is user-initiated. AXION guides the user but never redistributes Apple software.
- AC: from Windows, a remote-Mac session reaches a booted simulator and runs a tap.

**013 Skills and marketplace**

- REQ-013-01 Skills shall follow the open Agent Skills layout (a folder with `SKILL.md` and resources), loaded on demand, and creatable and editable in-app.
- REQ-013-02 Marketplace entries shall show publisher identity, signature, version, and declared permissions; installation requires review. A skill can never exceed the user’s granted permissions, and its scripts run sandboxed.

**014 Agent teams**

- REQ-014-01 The user shall define agents with a role, goal, tools, and model (for example planner, coder, tester, reviewer) and choose an orchestration pattern (sequential, parallel, supervisor).
- REQ-014-02 Each agent shall work in an isolated git worktree; merges require review.
- REQ-014-03 A live team view shall show status, cost, messages, and human checkpoints, with per-team budget caps.

**015 Automations**

- REQ-015-01 Triggers: schedule, file change, git event, local webhook, manual. Runs execute headless under a stored permission profile that cannot exceed what the user approved.
- REQ-015-02 The system shall keep run history, notify on completion or failure, retry per policy, and define behavior for runs missed while the app was closed.

**016 Office and documents**

- REQ-016-01 The agent shall create and edit XLSX (formulas, charts), PPTX, DOCX, and PDF (fill, merge, extract, optional OCR), with in-app preview and preservation of unmodified content.
- REQ-016-02 Output shall pass round-trip tests with reference libraries. Native Rust libraries are preferred; bundled tools require an ADR.

**017 Scientific writing**

- REQ-017-01 Typst projects compile in-app; LaTeX uses a managed distribution chosen by ADR. Live preview, BibTeX and CSL citations, figure generation, reference linting, and submission templates.
- REQ-017-02 When a TeX distribution cannot be installed, the system shall fall back to the Typst path with a conversion helper.

**018 Code intelligence**

- REQ-018-01 The system shall parse major languages with tree-sitter, manage LSP servers (downloaded with consent), and build a symbol index and code property graph that the agent can query.
- REQ-018-02 Incremental updates shall complete under 1 s per file change; initial indexing targets are set in the plan for a 1M-line repository.

**019 Voice input**

- REQ-019-01 Push-to-talk and dictation with a local speech-to-text option and an optional provider option; language auto-detect including Indonesian; audio never leaves the device unless the user selects a cloud engine; a visible recording indicator is always shown.

**020 Packaging, updates, telemetry**

- REQ-020-01 Signed installers for Windows, notarized macOS builds, and Linux packages (AppImage, deb, rpm, Flatpak).
- REQ-020-02 Auto-update with signature verification and rollback. Telemetry is off by default, opt-in, and its payload is inspectable. Crash reports are stored locally and sent only after user review.

## Part 5 — Architecture and plan seeds

### 5.1 Workspace crates

| Crate | Responsibility |
| --- | --- |
| `axion-app` | Binary, dependency wiring, startup |
| `axion-ui` | Slint components, view-models, theme (depends on core abstractions only) |
| `axion-core` | Domain types, events, ports (traits); no I/O |
| `axion-store` | redb adapter, migrations, blob store, search |
| `axion-providers` | Model gateway adapters and stream normalization |
| `axion-auth` | Keychain, OAuth flows, credential import and refresh, fingerprint registry, account rotation, health probes |
| `axion-shim` | Loopback translation shim, cookie jar, SSE re-framing, rule engine |
| `axion-adapters` | User-defined adapter format, template engine, live test |
| `axion-agent` | Agent loop, context manager, planner, checkpoints |
| `axion-tools` | Tool registry and built-in tools |
| `axion-mcp`, `axion-acp` | Protocol clients (and optional servers) |
| `axion-sandbox` | OS confinement per platform |
| `axion-surface` | Shared “remote surface” abstraction: frames in, input out |
| `axion-browser` | Chromium manager, CDP, screencast |
| `axion-android`, `axion-ios` | Runtime managers, device control, remote-Mac transport |
| `axion-docs` | Office and scientific documents |
| `axion-code` | Code intelligence |
| `axion-skills`, `axion-automation`, `axion-voice`, `axion-update`, `axion-telemetry` | Remaining features |

### 5.2 Core runtime flow

```
User ─▶ Composer ─▶ Session service ─▶ Agent loop ─▶ Provider gateway ─▶ Model
                                          │  ▲                            │
                                 tool call │  │ result              stream events
                                          ▼  │                            ▼
                      Permission engine ─▶ Tool executor ─▶ Sandbox     Event log (redb)
                                               │                            │
                     Browser / Android / iOS / Docs / MCP                   ▼
                                                                   UI projection (Slint)
```

The auth resolver sits beside the gateway: the gateway asks for a credential for the selected provider and account, the resolver returns the highest healthy ladder level, and rotates or demotes on failure. The shim is one resolver backend among eight, not a special case.

### 5.3 Threading and rendering

Slint runs on the main thread; a multi-threaded tokio runtime handles everything else. Cross-thread UI updates use weak window handles and `invoke_from_event_loop`. List models update in batches no faster than 60 Hz. Streamed frames upload through shared pixel buffers; if copies prove too slow in spike S-03, evaluate GPU texture sharing.

### 5.4 redb data design

Tables (seed): `meta`, `profiles`, `workspaces`, `sessions`, `events`, `message_views`, `artifact_index`, `providers`, `accounts` (no secrets), `auth_level_health`, `probe_log`, `adapter_defs`, `shim_rules`, `turn_queue`, `model_cache`, `skills`, `automations`, `runs`, `audit_log`, `search_index`. Design rules: one writer actor, concurrent readers; big-endian composite keys for ordered range scans; versioned binary values with a schema-version tag; blobs in a content-addressed directory; automatic backup before migration.

### 5.5 ADR backlog (decide before G3)

| ADR | Topic |
| --- | --- |
| 0001 | Project license and Slint license option |
| 0002 | Crate layout and dependency rules |
| 0003 | Async runtime and Slint threading model |
| 0004 | Event-sourced session model |
| 0005 | redb schema and search index |
| 0006 | Canonical message model and provider abstraction |
| 0007 | Subscription ladder, credential reuse, and fingerprint registry |
| 0008 | Tool schema, MCP and ACP strategy |
| 0009 | Sandbox strategy per OS |
| 0010 | Embedded browser approach (spike S-02) |
| 0011 | Remote surface abstraction and frame transport (spike S-03) |
| 0012 | Android control path (spike S-04) |
| 0013 | iOS control path and remote-Mac transport (spike S-05) |
| 0014 | Document engines |
| 0015 | LaTeX strategy and Typst fallback |
| 0016 | Code intelligence stack |
| 0017 | Update channel and signing |
| 0018 | Internationalization |
| 0019 | Skills trust model |
| 0020 | Secrets vault for test credentials |
| 0021 | Capability-file format, signing, rollout, and offline fallback |
| 0022 | Multi-account rotation and quota policy |
| 0023 | Shim architecture, rule format, and threat model |
| 0024 | Custom adapter format and template engine |
| 0025 | Turn queue and degradation policy |

### 5.6 Mandatory spikes (in `spikes/`, each ends with a written result)

- S-01 Slint with tokio: smooth streaming and scrolling of a 10,000-message transcript.
- S-02 Managed Chromium through CDP, screencast into Slint at 720p.
- S-03 Frame upload path performance and CPU cost.
- S-04 Android headless provisioning and emulator frame and input path on all three OSs, plus physical-device fallback.
- S-05 simctl plus input injection on macOS, plus remote-Mac over SSH.
- S-06 OS sandbox prototypes for shell execution.
- S-07 redb event-log crash recovery under forced kills.
- S-08 Provider stream adapters replaying recorded fixtures.
- S-09 Subscription ladder: for two providers, prove at least three levels work end-to-end, prove automatic fallback when a higher level is broken, and prove the source CLI keeps working after credential reuse.
- S-10 Shim viability: cookie jar, CSRF, SSE re-framing, challenge handling, and a measured latency budget.
- S-11 Degradation continuity: network pull mid-turn, queue, local-model continuation, and reconnect resolution.
- S-12 Software-emulation and physical-device Android paths on a host without virtualization.

## Part 6 — UI/UX direction

The existing screens are a solid base. The main gap is the *work surface*: where the user watches and steers the browser, emulator, files, and diffs while the AI works.

### 6.1 Principles

The transcript is the center. Work surfaces dock beside it. Every AI action is visible and interruptible. Mode, permission, model, and cost are always shown. Simple by default, powerful through the command palette. No control is ever disabled without a stated reason and a next action.

### 6.2 Information architecture

- **Top bar**: logo, sidebar toggle, session tabs with a new-tab button, command search (Ctrl or Cmd+K).
- **Left sidebar**: New Session; Workspace (Home, Automations, Agent Teams, Marketplace & Skills); Workspaces with sessions grouped by project and status; Settings; profile chip.
- **Main canvas**: Home (welcome, composer, quick workflows) or Session (transcript and composer).
- **Right dock**: tabs for Files, Changes, Terminal, Browser, Emulator, Tasks, and Artifacts; resizable, splittable, detachable. Opening Browser or Emulator narrows the transcript.
- **Status bar**: workspace and git branch, permission mode, model, active account and level, token and cost meter, runtime indicators, connectivity state, and an always-visible red **kill switch**.

### 6.3 Screens to specify (low-fidelity wireframe, states, and acceptance criteria for each)

Home; Session; Approval dialog; Connection Center; Runtime Manager (Android, iOS, Browser); Device and browser dock; Agent Teams board; Automations list and run history; Marketplace; Settings; Onboarding steps 1 to 5; Degradation banner and turn queue.

### 6.4 Home improvements

Each quick workflow opens a guided preset instead of only filling the prompt: **Build Software** (stack and repo detection), **Mobile & Web** (framework detection, device picker, run and preview), **Office & Reports** (file picker and template), **Scientific Paper** (Typst or LaTeX template), **Autonomous Task** (goal, budget, permission profile). Add recent sessions and a “resume” action.

### 6.5 Design system

Tokens for color, type, spacing, radius, elevation, and motion. Components: Button, Chip, Tab, virtualized List, TextArea with @ and / completion, CodeView, DiffView, Terminal, Card, Dialog, Toast, Tooltip, Toggle, Slider, Table, Tree, SplitPane, Skeleton, DisabledReason. Motion at or below 150 ms and honoring reduced-motion. Density modes, font scaling, RTL readiness.

### 6.6 Agent activity UX

Tool-call cards with status (queued, running, awaiting approval, succeeded, failed), collapsible output, and links to artifacts. An “AI is controlling the browser or emulator” overlay with instant takeover. Approvals appear in context, never as surprise modal walls. A timeline scrubber lets the user replay a session.

### 6.7 Web and mobile test UX

A responsive matrix view shows screenshots across viewports side by side with highlighted layout issues. The agent lists issues it found, and a single action triggers fix and retest.

### 6.8 Connection Center UX

Per provider: the eight levels with status badge, last-verified date, source link, and health state; the active level highlighted; account switcher with quota state; diagnostics panel showing the last failing step; a “try next level” action that walks the ladder; a “wire it yourself” action prefilled with the last good template; expandable inline disclosure text; and a “copy instructions” card for manual capture.

### 6.9 Degradation UX

A persistent, dismissible banner states what failed, what is running instead (queue, local model, reduced level), and a retry action. Queued turns show a clock badge and resolve visibly. Nothing degrades silently.

### 6.10 UI deliverables at G1

Low-fidelity wireframes in each feature folder, high-fidelity Slint prototypes for Home, Session with dock, the Approval dialog, the Connection Center, and the degradation banner, plus snapshot tests for all nine themes.

## Part 7 — Roadmap and milestones

Each milestone ends with a demo script, exit criteria, and its own G5 gate.

| Milestone | Focus | Exit criteria |
| --- | --- | --- |
| M0 Foundations | Workspace, CI, tokens and themes, storage skeleton, spikes S-01, S-07, S-08 | CI green on 3 OSs; themes switch live; crash-recovery test passes |
| M1 Chat core | Provider gateway (API keys), sessions, transcript UI, keychain, functional onboarding | Chat with three providers; sessions persist across restarts |
| M2 Agent and tools | Agent loop, fs, shell, git tools, permission engine, checkpoints, diff view, kill switch v1 | Agent edits a repo with approvals; undo restores state |
| M3 Connectivity | MCP client, ACP host, Connection Center, ladder L0–L7 for prioritized providers, shim, custom adapters, rotation, capability file, health probes | Every listed provider has one green level; fallback, diagnostics, manual capture, and shim replay are demonstrated; an MCP tool is used by the agent |
| M4 Degradation and sandbox | Turn queue, local-model continuation, offline mode, per-OS sandbox, egress allowlist, audit log, threat-model review | Network pull mid-turn queues and resolves; escape attempts in the suite are blocked |
| M5 Browser | Chromium manager, CDP tools, dock view, responsive matrix, flow recording, installed-browser fallback | Agent builds a web page, tests five viewports, and logs in through a recorded flow |
| M6 Android | Runtime manager, AVDs, emulator view, agent tools, framework flows, software and physical-device paths | On a host without virtualization, an app builds, installs, and is tapped by the agent |
| M7 iOS | simctl on macOS, remote-Mac over SSH, cloud-device MCP, framework fallback | Same demo as M6 on a Mac and from Windows via remote Mac |
| M8 Workflows | Skills, marketplace, agent teams, automations | A three-agent team ships a feature; a scheduled automation runs headless |
| M9 Documents and science | Office, Typst, LaTeX with Typst fallback | Agent produces XLSX, PPTX, PDF, and a compiled paper with citations |
| M10 Intelligence and voice | Code intelligence, voice input | Symbol and call-graph queries answer within budget; local dictation works |
| M11 Release | Hardening, packaging, updater, documentation, beta | Signed installers, update and rollback verified, every listed provider green, release checklist complete |

## Part 8 — Templates

### 8.1 `spec.md`

```
# Feature NNN — <Name>
Status: Draft | In review | Approved · Owner · Last updated

## 1. Overview and context
## 2. Goals and non-goals
## 3. User stories
## 4. Functional requirements (EARS)
   | ID | Requirement | Priority (MUST/SHOULD/MAY) | Source |
## 5. Acceptance criteria (Given/When/Then), each linked to REQ IDs
## 6. Non-functional requirements (measurable)
## 7. Edge cases and failure modes
## 8. Path when blocked (per requirement)
## 9. Security and privacy considerations
## 10. Out of scope
## 11. Assumptions
## 12. Open questions  [NEEDS CLARIFICATION: ...]
```

### 8.2 `plan.md`

```
# Plan — Feature NNN
## 1. Summary and approach
## 2. Constitution check (pass or fail per article; justify any deviation)
## 3. Architecture and components (diagram)
## 4. Data model and storage (tables, keys, migrations)
## 5. Contracts (traits, events, tool schemas, protocols)
## 6. Key decisions (ADR links, alternatives rejected)
## 7. Test strategy (unit, contract, integration, e2e, UI snapshot, performance)
## 8. Fallback implementations and degradation behavior
## 9. Security and threat notes
## 10. Rollout, migration, rollback
## 11. Risks and mitigations
## 12. Research references (repository@commit, URL, access date)
```

### 8.3 `tasks.md`

```
# Tasks — Feature NNN
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A — Contracts and failing tests
- [ ] TASK-NNN-01 Write failing contract tests for ...            (AC-NNN-01)
## Phase B — Preferred implementation
- [ ] TASK-NNN-02 [P] Implement ...                                (REQ-NNN-02)
## Phase C — Fallback and degradation
- [ ] TASK-NNN-03 [P] Implement fallback for ...                    (REQ-NNN-04)
## Phase D — Integration and UI
## Phase E — Hardening, docs, evidence

Task Definition of Done: code + tests + docs + traceability updated,
clippy and fmt clean, evidence attached (test output, screenshot, or recording).
```

### 8.4 ADR template

```
# ADR-NNNN — <Title>
Status: Proposed | Accepted | Superseded by ADR-XXXX
## Context and decision drivers
## Options considered (with evidence: repository@commit, URL, spike result)
## Decision
## Fallback if the decision fails
## Consequences (positive, negative, follow-ups)
```

### 8.5 Gate Report template

```
# Gate Gx Report — <date>
1. What was completed (with links)
2. Evidence (tests, spikes, screenshots, sources)
3. Decisions made (ADR links) and assumptions added
4. Risks and unknowns (with owners)
5. What was blocked, what ships instead, and the issue IDs
6. Open questions for the product owner (max 5, each with a recommended default)
7. Proposed next phase and estimate
```

### 8.6 `provider-compliance.md` entry template

```
# Provider — <name>
Last verified: <date> · Verified by: <agent/human> · Spike: S-09 · Green level: <Lx>

| Level | Status | Evidence (URL / repo@commit / spike) | Last worked | Notes |
| L0 official OAuth | official / tolerated / unofficial / fragile / untested | | | |
| L1 local credential reuse | ... | | | store path and format |
| L2 manual capture | ... | | | instructions card |
| L3 subprocess | ... | | | binary, protocol |
| L4 own OAuth client | ... | | | client_id, scopes, redirect |
| L5 fingerprint matching | ... | | | headers, markers |
| L6 shim | ... | | | endpoints, selectors, transforms |
| L7 browser transport | ... | | | profile, extraction |

ToS excerpt (quoted, with date) · Known restrictions · Patch latency history · Disclosure text · Open issues
```

### 8.7 Blocked-report snippet (required in every gate report and PR description)

```
Blocked: <capability>
Tried: <levels or workarounds, with evidence links>
Result: <what actually failed>
Ships instead: <the path that works>
User loses: <the delta>
Issue: <ID and fix plan>
```

## Part 9 — Open decisions for the product owner

The agent must raise each item at the gate shown and must not decide it silently.

| # | Decision | Why it matters | Ask at |
| --- | --- | --- | --- |
| 1 | Project license (for example GPL-3.0 or a permissive license) | Slint’s license options constrain which licenses are compatible | G0 |
| 2 | Supported operating systems and minimum versions | Drives sandbox, emulator acceleration, and packaging work | G0 |
| 3 | Token Harbor details (API style, base URL, auth) and the default gateway list | Needed for the provider spec | G1 |
| 4 | The **release-blocking provider list** — which providers must be green at ship time, and how many accounts per provider | Directly sets the size of the connectivity work | G1 |
| 5 | Risk-disclosure wording and rotation aggressiveness (rotate on first 429 or only on hard quota) | Throughput versus ban risk | G1 |
| 6 | Browser engine: bundle a managed Chromium or reuse the user’s Chrome or Edge | Affects control reliability, download size, and updates | G3 |
| 7 | Reference hardware for performance budgets | Budgets are meaningless without a baseline | G3 |
| 8 | Marketplace hosting: curated Git registry or hosted service | Determines trust model and cost | G1 |
| 9 | Default theme (the setup screen shows Crisp Light selected while Obsidian Dark is labeled default) | First impression and snapshot baselines | G1 |
| 10 | Telemetry policy: none, or strictly opt-in | Constitution Article I | G1 |
| 11 | Remote Mac and cloud-device paths in v1, and which cloud providers | Scope and testing cost | G1 |
| 12 | UI languages beyond English and Indonesian | Translation workflow | G1 |
| 13 | Meaning and scope of “CPG” in Build Software | Defines code-intelligence depth | G1 |
| 14 | Distribution channels and code-signing certificates | Release planning | G3 |
| 15 | May a provider’s own CLI be bundled as a managed runtime, or only detected if installed | L3 reliability versus install size | G3 |
| 16 | Health-probe policy: interval, whether opt-in network, and how loudly to demote a level | Detection speed versus privacy | G3 |

## Part 10 — Kickoff checklist

1. Create the repository skeleton from section 2.1 (empty files with headings are enough).
2. Save this document in the repository as `.specs/product/seed-package.md` so the agent can read Parts 2 to 9.
3. Paste Part 1 as the first message to your coding agent.
4. At G0, read `provider-compliance.md` first — as a map of what to try, not a list of what is allowed.
5. Approve each gate in writing, answer the Part 9 questions at the indicated gate, and never let implementation start before G3.
6. Enforce one habit from day one: any time the agent says “cannot”, it must produce the 8.7 blocked-report block. No block report, no accepted answer.