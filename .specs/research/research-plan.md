# Phase 0 — Research Plan

Status: G0 approved 2026-12-01 · Owner: research lead · Started: 2026-12-01 · Next: G1 review
Governing rules: [seed package](../product/seed-package.md) §1.5, §1.9, §1.10 and
[constitution](../constitution.md) Articles IV and VI.

This plan converts the seed's 14 research areas into executable work packets and records what is
already known so the team does not pay twice. It is a living document: the execution log (§10)
and the [references registry](references.md) are updated at every checkpoint.

## 1. Purpose and scope

Phase 0 produces the evidence base for G0:

1. `.specs/research/findings/R01..R14-*.md` — one file per area, in our own words, every claim
   cited with `repo@commit` or URL + access date.
2. [references.md](references.md) — every repository/URL consulted, with commit hash, SPDX license,
   access date, and which area used it.
3. [provider-compliance.md](provider-compliance.md) — per provider, a map of the supported ladder
   (L0–L5; L6/L7 removed by ADR-0026): what to try, evidence pointer, status label, last verified.
4. ADR **drafts** for decisions research already constrains (license, crate layout, and options
   tables for ladder/browser/sandbox/storage choices). Final ADRs remain at G3.
5. A G0 Gate Report using seed §8.5.

**Non-goals for Phase 0:** production code, feature specs, final ADRs, and spike results. Spikes
are Phase 3 deliverables (S-01 … S-12); Phase 0 may write a spike brief but may not claim its
result. No provider login, no credential use, no execution of cloned code.

## 2. Method rules

- **Primary sources first.** Official docs, specifications, and source code beat blog posts.
  Verify dates; this field changes monthly. Every protocol fact carries an access date, and any
  claim older than 30 days is re-verified before G0.
- **Triangulate.** Every architectural decision needs at least two independent references or a
  spike result. A single-source claim is recorded as `[NEEDS CLARIFICATION]`, not as a finding.
- **Pin and license.** Clones use `git clone --depth 1` into `.references/<owner>__<repo>/`
  (git-ignored). Record the commit hash and the SPDX license read from the repository. Never
  assume the seed's guess is correct.
- **License hygiene.** MIT / Apache-2.0 / BSD code may inspire design, and may be copied only
  with attribution in `THIRD_PARTY_NOTICES.md`. GPL/AGPL/SSPL/source-available/unlicensed code is
  read-only: extract behavior, write findings in our own words, never paste code.
- **Safety hygiene.** Treat clones as untrusted. Do not run install scripts, builds, binaries, or
  tests. No real credentials. Do not star, fork, comment, or open issues/PRs in third-party
  repositories.
- **Reverse engineering is in scope** (seed §1.5): reading another client's source to learn a
  header set, token format, or PKCE flow is expected. Cite file and commit; describe behavior in
  our own words.
- **Honesty.** Unknowns stay unknown. A negative result is a finding and gets the §8.7 blocked
  report shape when it affects a capability.

## 3. Inputs and current coverage

### 3.1 Baseline audit (local evidence)

[`findings/R00-baseline-audit.md`](findings/R00-baseline-audit.md) records the measured starting
point: 9 workspace crates, 27 integration-test files (35 test functions), Slint views and components, 9 themes
(8 palettes + System Sync), 11 locales, `cargo check --workspace` green with 0 warnings in 33.3 s,
and the missing infrastructure (no git, CI, `rust-toolchain.toml`, `deny.toml`, `.specs` gates).
Read it before planning any rework: the seed's "UI shell" description is stale (assumption A-001).

### 3.2 Prior research inputs

`docs/research/01–04*.md` (Indonesian, sources accessed 2026-11-30) are valid Phase 0 inputs:

| Document | Covers | Pinned evidence |
| --- | --- | --- |
| `01-product-synthesis.md` | R13 UX/competitive patterns | URLs only |
| `02-agent-runtime.md` | R1 harness, context, sub-agents, large-repo coding | Codex `ae78265…`, OpenCode `88b03b9…`, Aider `5dc9490…` |
| `03-provider-integrations.md` | R2/R3 providers, OAuth, connectors, local models | URLs only (OpenAI, Anthropic, Google, GitHub, Microsoft) |
| `04-workflows-tools.md` | R11/R13 office, research, tools, MCP/ACP/skills pointers | URLs only |

Consolidation rule: findings summarize in English, cite the original doc section *and* the
primary source, and re-date time-sensitive claims. Broken relative links to the removed
`.agent/specs/*` tree are fixed during consolidation (assumption A-011).

### 3.3 Coverage matrix

Status: **C** = covered by prior evidence (refresh needed) · **P** = partial · **G** = gap.
Priority orders the work; milestone shows where the finding is consumed, not where it is produced.

| # | Area | Status | Existing evidence | Priority | Consumed by | Output |
| --- | --- | --- | --- | --- | --- | --- |
| R1 | Agent harness design | P (3/9 projects) | `docs/research/02` | P0 | M2, ADR-0004/0006 | `R01-agent-harness-design.md` |
| R2 | Provider protocols | P (docs-level) | `docs/research/03`; `axion-providers` code | P0 | M1, ADR-0006 | `R02-provider-protocols.md` |
| R3 | Subscription connectivity | P (L0–L3 only) | `docs/research/03` | P0 | M3, ADR-0007/0021 | `R03-subscription-connectivity.md` |
| R4 | Tool protocols (MCP/ACP/skills) | P | `axion-core/mcp.rs`; `docs/research/04` | P1 | M3, ADR-0008 | `R04-tool-protocols.md` |
| R5 | Slint at scale | G | local UI only | P0 | M0/G1, ADR-0001/0003/0018 | `R05-slint-at-scale.md` |
| R6 | Embedded browser | P | `axion-runtime-browser` + tests | P1 | M5, ADR-0010/0011 | `R06-embedded-browser.md` |
| R7 | Android runtime | P | `axion-runtime-mobile/android.rs` | P2 | M6, ADR-0012 | `R07-android-runtime.md` |
| R8 | iOS runtime | P | `android.rs` sibling `ios.rs` | P2 | M7, ADR-0013 | `R08-ios-runtime.md` |
| R9 | Sandboxing and safety | G | `axion-runtime-desktop/safety.rs` | P0 | M4, ADR-0009 | `R09-sandboxing-safety.md` |
| R10 | Storage (redb) | P | `axion-storage` + savepoint test | P0 | M0/M1, ADR-0005 | `R10-storage-redb.md` |
| R11 | Documents and science | P | `axion-runtime-office`; `docs/research/04` | P2 | M9, ADR-0014/0015 | `R11-documents-science.md` |
| R12 | Code intelligence | P | `axion-codegraph` (tree-sitter) | P2 | M10, ADR-0016 | `R12-code-intelligence.md` |
| R13 | UX of agent products | C | `docs/research/01`/`04` | P0 (G1 input) | G1, feature 001/009 | `R13-agent-product-ux.md` |
| R14 | Transport shims | G | none | P1 | M3, ADR-0023 | `R14-transport-shims.md` |

## 4. Research packets

Each packet lists the questions to answer, repositories to clone and study, primary sources to
verify, and the acceptance bar for the finding file. Repositories marked **(verify)** need an
existence/maintenance/license check before cloning; the seed list is a starting point, not truth.

### R1 — Agent harness design

- **Questions.** Agent loop shape; context compaction and pinned context; tool-call schema
  conventions; permission prompt UX; sub-agent isolation and budgets; session persistence and
  replay; streaming/backpressure; cancellation and kill semantics; checkpoint/undo.
- **Clones.** `openai/codex` (Rust; read `codex-rs/app-server`, sandbox, protocol — already pinned
  `ae78265…`); `anomalyco/opencode` (MIT; subagent/compaction — pinned `88b03b9…`);
  `Aider-AI/aider` (Apache-2.0; repo map — pinned `5dc9490…`); `block/goose` (verify; Rust agent
  loop); `cline/cline` (verify); `All-Hands-AI/OpenHands` (MIT); `google-gemini/gemini-cli`
  (verify); `zed-industries/zed` (GPL-3.0, read-only).
- **Primary sources.** Each project's docs and architecture notes; ACP session model (R4).
- **Acceptance.** A comparison table: loop, compaction, sub-agents, persistence, permissions,
  cancellation; adopt/reject per AXION invariant; the schema our agent port must expose; ≥ 2
  independent references per decision. Feeds ADR-0004/0006 and S-01.

### R2 — Provider protocols

- **Questions.** Exact request/response and streaming event shapes for OpenAI Chat Completions,
  OpenAI Responses, Anthropic Messages, and Gemini; tool calling, parallel tools, reasoning
  payloads, prompt caching, vision parts; usage accounting; error and rate-limit semantics;
  retry/backoff headers; compatibility shims (Ollama/OpenRouter).
- **Clones / sources.** Official API references (access-dated); `rust-genai`, `async-openai`,
  `rig` source for wire-level details; OpenRouter docs; OpenAPI/JSON schemas if published.
- **Existing assets.** `crates/axion-providers/src/{ir,sse,openai_chat,openai_responses,anthropic,gemini,gateway}.rs`
  and recorded-fixture tests — use them as a second reference, not as truth.
- **Acceptance.** One normalized event model table (text, reasoning, tool call, usage, error) with
  a field map per provider; a fixture plan per adapter; fuzz/parse edge cases; documented lossy
  conversions for mid-session model switches. Feeds ADR-0006 and M1.

### R3 — Subscription connectivity

- **Questions.** Per provider: where local credentials live and their format; public client IDs,
  PKCE flows, scopes, redirect URIs; which headers/betas/system markers are required server-side;
  subprocess/stream-json/ACP interfaces; quota and rate-limit semantics per plan; historical
  breakage and patch latency; bot-challenge behavior.
- **Clones / sources.** `anthropics/claude-code` (not open source — installed-package behavior and
  docs only; no code copying), `openai/codex`, `google-gemini/gemini-cli`, `charmbracelet/crush`
  (verify), `google-gemini/gemini-cli` docs, Zed/Copilot Chat extension (verify license),
  provider status pages, ToS excerpts with dates.
- **Must stay out of scope.** No login, no token capture, no account use. Evidence is docs,
  public source, and issue-tracker history only.
- **Acceptance.** [provider-compliance.md](provider-compliance.md) filled L0–L5 per provider with
  status label (`official`/`tolerated`/`unofficial`/`fragile`/`untested`), evidence, last-worked
  date; a breakage/patch history table; disclosure text per non-official level; at least one
  viable level per provider *hypothesis* (green claims wait for S-09). Feeds ADR-0007/0021/0022
  and the G1 release-blocking list.

### R4 — Tool protocols (MCP, ACP, skills)

- **Questions.** Current MCP spec revision and transport rules (stdio, streamable HTTP); tool
  annotations, output limits, cancellation; `rmcp` crate maturity and license; ACP spec version,
  session/permission model, Rust crate; Agent Skills folder format and trust boundaries; tool
  schema conventions worth adopting.
- **Clones / sources.** MCP specification repository and `rmcp`; ACP spec site + Rust crate;
  `agentskills.io` spec; `axion-core/mcp.rs` as the current implementation.
- **Acceptance.** Versioned protocol matrix (spec revision → what we implement); threat notes for
  untrusted tool output; decision on AXION-as-MCP-server (ADR-0008); skills trust model input for
  ADR-0019. Feeds feature 007/013.

### R5 — Slint at scale

- **Questions.** Slint 1.19 + tokio threading model; list virtualization for 10k messages;
  theming and live theme switch; i18n workflow; accessibility; UI testing/snapshot strategy;
  streaming frame rendering; code-editor and terminal widget options; **licensing options and
  compatibility with the project license** (critical for ADR-0001); binary size and startup.
- **Sources.** Slint docs and examples (`slint-ui/slint`, docs site), Slint licensing pages,
  official forum/changelog, existing Slint applications; local `ui/` audit.
- **Acceptance.** Licensing options table with exact terms and eligibility; threading recipe
  (main thread, weak handles, `invoke_from_event_loop`, batch ≤ 60 Hz); virtualization and
  snapshot-test approach; perf budget hypotheses for S-01; accessibility/i18n gaps. Feeds
  ADR-0001/0003/0018 and M0.

### R6 — Embedded browser

- **Questions.** Managed Chromium via CDP vs `wry`, CEF, Servo; screencast frame path into Slint;
  input forwarding (mouse/keyboard/IME); device emulation; accessibility-tree snapshots; console
  and network logs; profile isolation; bot challenges; fallback to installed Chrome/Edge;
  security of a controllable browser.
- **Sources.** `chromiumoxide`, `chrome-devtools-mcp`, Playwright MCP, `browser-use`,
  Stagehand, `tauri-apps/wry`, `cef-rs` (verify), `servo/servo` (MPL-2.0, read-only), CDP docs;
  local `axion-runtime-browser` (CDP, compositor, picker) and its tests.
- **Acceptance.** Option comparison with a recommended primary and a shipped fallback; frame
  transport plan for S-02/S-03 with 24 fps / 720p and < 100 ms input targets; takeover and
  safety UX; ADR-0010/0011 drafts. Feeds feature 010 and M5.

### R7 — Android runtime

- **Questions.** Headless SDK provisioning (cmdline-tools, platform-tools, build-tools, emulator,
  system images), resumable downloads and checksums; license acceptance flow; KVM/WHPX/
  Hypervisor.framework detection; emulator gRPC vs scrcpy vs adb frame/input; UI hierarchy
  inspection; AVD presets; software emulation; physical device over adb/WiFi with QR pairing;
  JDK management; framework detection (Flutter, React Native/Expo, Gradle).
- **Sources.** Android SDK/emulator docs, emulator gRPC docs, `Genymobile/scrcpy`,
  `mobile-dev-inc/maestro`, `appium/appium`, Flutter/RN toolchain docs; local
  `axion-runtime-mobile/android.rs` and AVD test.
- **Acceptance.** Provisioning and acceleration decision tree per OS; a single device-control
  surface shared by emulator and physical device; fallback matrix for no-virtualization hosts;
  ADR-0012 draft and S-04/S-12 briefs. Feeds feature 011 and M6.

### R8 — iOS runtime

- **Questions.** `xcrun simctl` capabilities; frame capture and input injection options (`idb`,
  AXe, XcodeBuildMCP); UI inspection and logs; Xcode/CLT detection and user-initiated install;
  remote-Mac over SSH transport; cloud-device MCP services; legal limits on Apple software.
- **Sources.** Apple `simctl` docs, `facebook/idb` (verify), `cameroncooke/XcodeBuildMCP` (verify),
  AXe docs, cloud device providers; local `axion-runtime-mobile/ios.rs` and cross-platform test.
- **Acceptance.** macOS native path plus three non-macOS paths (remote Mac, cloud MCP,
  cross-platform fallback) with cost/latency/legal notes; ADR-0013 draft and S-05 brief. Feeds
  feature 012 and M7.

### R9 — Sandboxing and safety

- **Questions.** Filesystem and network confinement per OS: Landlock + seccomp (Linux), Seatbelt
  (macOS), restricted token/AppContainer (Windows); command-approval UX; egress allowlists;
  prompt-injection defenses for untrusted tool/web/document output; kill-switch stopping process
  trees within 1 s; audit-log design.
- **Sources.** Codex sandbox code (Apache-2.0), OS documentation, OWASP LLM Top 10, `axion-runtime-desktop/safety.rs`.
- **Acceptance.** Per-OS guarantee table (enforced / partial / unavailable) with the exact
  mechanism; weaker-guarantee UI text; approval and kill-switch behavior; ADR-0009 draft and S-06
  brief. Feeds M4 and the threat model.

### R10 — Storage (redb)

- **Questions.** redb 2.6 transaction model and durability; one-writer/many-reader design; key
  encoding for ordered scans; schema versioning and migration with backup; event-sourced session
  log and materialized views; crash recovery; full-text search (tantivy or alternatives) under
  200 ms for 100k messages; content-addressed blobs; encryption at rest; export/import.
- **Sources.** redb docs and source, tantivy docs, `axion-storage` code (`schema`, `migrations`,
  `savepoint`) and `storage_contract` test.
- **Acceptance.** Table/key design proposal; migration and backup procedure; crash-recovery test
  plan for S-07; search index ADR input; encryption decision. Feeds ADR-0005 and M0/M1.

### R11 — Documents and science

- **Questions.** Native Rust vs bundled tools for XLSX (formulas/charts), PPTX, DOCX, PDF (fill,
  merge, extract, OCR); round-trip fidelity testing; Typst compilation in-process; LaTeX
  distribution strategy; BibTeX/CSL citations; figure generation; license implications of
  LibreOffice/Pandoc/Typst/Tectonic.
- **Sources.** `rust_xlsxwriter`, `calamine`, `docx-rs`, `lopdf`, `pdfium-render`, `typst`,
  `tectonic`, Pandoc, LibreOffice CLI docs; local `axion-runtime-office` and pipeline test.
- **Acceptance.** Engine matrix per format with fidelity risks and licenses; ADR-0014/0015
  drafts; round-trip test fixtures plan. Feeds feature 016/017 and M9.

### R12 — Code intelligence

- **Questions.** Meaning and scope of "CPG" for Build Software (open decision #13); tree-sitter
  grammar coverage; LSP client architecture and server provisioning; symbol index and call graph;
  semantic search; incremental updates under 1 s per file; 1M-line repository targets.
- **Sources.** `tree-sitter`, `rust-analyzer`, `joernio/joern`, LSP spec, local `axion-codegraph`.
- **Acceptance.** Scope decision input for #13; stack recommendation with two references per
  choice; indexing budget hypotheses. Feeds ADR-0016 and M10.

### R13 — UX of agent products

- **Questions.** Patterns for sessions/tabs, approvals in context, diffs and artifacts, multi-agent
  views, onboarding, degraded/queued states, connection-center diagnostics; what to adopt vs
  reject for AXION's transcript-centric shell.
- **Sources.** `docs/research/01`, `docs/research/04`; Zed, Cursor, Codex app, Claude Code,
  Antigravity, Warp public docs; local UI flows (Home, Workbench, Mission Control, Settings,
  Onboarding).
- **Acceptance.** Pattern inventory mapped to AXION screens; low-fidelity wireframe briefs for
  G1 (§6.3 list); no control without a stated disabled reason. Feeds features 001/002/009 and G1
  UI deliverables.

### R14 — Transport shims

- **Questions.** Translating a cookie-authenticated web surface into a streamable API: SSE
  re-framing, header synthesis, cookie-jar persistence, CSRF, Cloudflare-class challenges,
  keep-alive; loopback security (ephemeral port + per-run bearer); latency budget.
- **Sources.** LiteLLM, one-api, clewd-style shims, browserless (license check), local none yet.
- **Acceptance.** Shim architecture and threat notes (ADR-0023 input); rule-file format that can
  be updated by the capability file; S-10 brief; challenge solve-and-resume flow. Feeds features
  021/023 and M3.

## 5. Open decisions mapped to research

Every Part 9 decision is researched, never decided silently. The gate column is where the owner
answers; the research column is what must exist before that gate.

| # | Decision | Research feeding it | ADR | Ask at |
| --- | --- | --- | --- | --- |
| 1 | Project license (GPL-3.0 vs permissive) | R5 licensing table, dependency license audit | 0001 | G0 |
| 2 | Supported OSes and minimum versions | R7/R8/R9 per-OS matrices | 0002/0009 | G0 |
| 3 | Token Harbor details and default gateways | R2/R14, provider docs | 0006/0024 | G1 |
| 4 | Release-blocking provider list + accounts/provider | R3, provider-compliance | 0007/0022 | G1 |
| 5 | Disclosure wording and rotation aggressiveness | R3 breakage/quota evidence | 0007/0022 | G1 |
| 6 | Bundle Chromium vs reuse installed Chrome/Edge | R6 option matrix, S-02 brief | 0010 | G3 |
| 7 | Reference hardware for performance budgets | R5/R6/R7 budgets, local benchmark | 0003/0011 | G3 |
| 8 | Marketplace hosting model | R4 skills trust, R13 | 0019 | G1 |
| 9 | Default theme | Local UI baseline (Obsidian Dark default, Crisp Light shown selected) | 0018 | G1 |
| 10 | Telemetry policy | R9 privacy evidence | 0020 | G1 |
| 11 | Remote Mac / cloud device in v1 | R8 cost/legal/latency | 0013 | G1 |
| 12 | UI languages beyond en/id | Local 11-locale baseline (A-007), R5 i18n | 0018 | G1 |
| 13 | Meaning/scope of "CPG" | R12 | 0016 | G1 |
| 14 | Distribution channels and signing | R5/R6 packaging, release docs | 0017 | G3 |
| 15 | Bundle provider CLIs or detect only | R1/R3 subprocess evidence | 0007/0020 | G3 |
| 16 | Health-probe policy | R3 probe evidence | 0021/0022 | G3 |

## 6. Reference acquisition protocol

```bash
# One shallow clone per reference; never inside cargo path crates.
git clone --depth 1 https://github.com/<owner>/<repo>.git \
  .references/<owner>__<repo>
git -C .references/<owner>__<repo> rev-parse HEAD          # pin
head -5 .references/<owner>__<repo>/LICENSE                # confirm SPDX
```

Record every clone in [references.md](references.md). If a repository is GPL/AGPL/SSPL or
unlicensed, mark it **READ-ONLY** and extract behavior only. Do not run builds, installs, or
tests. Use a temporary directory outside the build for any inspection that needs extraction.
Delete nothing from `.references/` until the reference is consolidated into a finding and the
registry row is marked consolidated.

## 7. Timeline and batching

Phase 0 is planned as three batches, roughly 10 research days. Each batch ends with updated
findings, registry, provider-compliance, and an execution-log entry. The G0 report is written
only after all batches pass their acceptance bars.

| Batch | Days | Work | Exit evidence |
| --- | --- | --- | --- |
| A — Foundations and connectivity | 1–3 | R1, R2, R3, R4; R13 refresh; license audit; ADR-0001/0002 drafts | R01–R04, R13 findings; licensing table; ladder map for the seed provider list |
| B — Surfaces and safety | 4–7 | R5, R6, R9, R10; local UI/storage audits; spike briefs S-01/02/06/07 | R05, R06, R09, R10 findings; ADR option tables; perf/crash test plans |
| C — Platforms, content, shims | 8–10 | R7, R8, R11, R12, R14; provider-compliance final pass; G0 report | R07, R08, R11, R12, R14 findings; full provider map; G0 Gate Report |

Dependency notes: R1/R4 inform R2's tool-call model; R3 depends on R2's error model; R5 licensing
blocks ADR-0001 and therefore release planning; R9 depends on R6/R7/R8 surface choices only for
where the sandbox boundary sits, not for the OS mechanics.

**If a batch slips:** ship the finding with an explicit "unknown" list and a
`[NEEDS CLARIFICATION]` marker; never pad a finding to look complete.

## 8. G0 exit checklist

- [ ] 14 finding files exist, each with sources, access dates, commit pins, and adopt/reject notes.
- [ ] Every third-party repository used has a registry row with commit + SPDX and a READ-ONLY mark
      where needed.
- [ ] provider-compliance.md covers every provider in the seed list with L0–L5 rows; "untested"
      is allowed, "assumed working" is not.
- [ ] ADR-0001 draft has exact Slint license terms, eligibility, and a compatibility analysis with
      the workspace license.
- [ ] ADR-0002 draft maps current 9 crates to the target layout with a migration sequence.
- [ ] Open decision #1 and #2 have evidence and a recommended default for the owner.
- [ ] Research risks and unknowns are listed with owners.
- [ ] G0 Gate Report published using seed §8.5; no production code written before approval.

## 9. Research risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Provider docs/terms change monthly | Stale findings | Access dates, 30-day re-verification, remote capability file design (ADR-0021) |
| Large clones slow the session | Schedule slip | Depth-1 clones, read only the needed paths, use raw GitHub file fetches when a clone is excessive |
| Copying code from copyleft references | License contamination | READ-ONLY discipline, clean-room notes, review before any code reuse |
| Login-gated docs unavailable | Blind spots | Record as unknown; use public issue trackers and source; do not bypass access controls |
| Single-source claims | Bad ADRs | Two-reference rule, explicit `[NEEDS CLARIFICATION]` |
| License incompatibility discovered late | Release blocker | ADR-0001 in Batch A; dependency license audit now |
| Research scope creep into spikes | Gate delay | Spike briefs only; spike results at G3 |

## 10. Execution log

| Date | Increment | Evidence |
| --- | --- | --- |
| 2026-12-01 | Baseline audit, SDD scaffold, seed package saved, constitution/assumptions seeded, plan written | `cargo check --workspace` exit 0, 0 warnings, 33.3 s; [R00](findings/R00-baseline-audit.md) |
| 2026-12-01 | Batch A started: Slint licensing verified from primary sources; ADR-0001 and ADR-0002 drafts written; R05 opened with local UI evidence | `cargo metadata` license expression; slint.dev pricing/terms (accessed 2026-12-01); [R05](findings/R05-slint-at-scale.md); [ADR-0001](../decisions/ADR-0001-license.md); [ADR-0002](../decisions/ADR-0002-crate-layout.md) |
| 2026-12-01 | Provider map opened as a documented-only map; no live verification | [provider-compliance.md](provider-compliance.md) |
| 2026-12-01 | Owner directive A-020: complete the SDD as the authoritative build reference; ADR-0001 and A-019 ratified at G0; 23 draft specs, backlog (97 REQ / 132 AC / 115 tasks), architecture and delivery plan generated; validator green | `scripts/validate_specs.py` → OK; [backlog.json](../backlog.json); [delivery plan](../plan/delivery-plan.md) |
| 2026-12-01 | Phase 0 execution: parallel research batch for R01–R14 with official-doc verification; test run cancelled by owner (deferred to M0) | Findings written; no test claim |
| 2026-12-01 | Findings written for R01–R14: R01/R02/R04/R13 covered; R03 partial (documented only, no live token); R05/R06/R07 in progress pending spikes; R08/R09/R10 researched; R11 partial; R12/R14 decided. Provider map and references updated; 8 baseline defects recorded. | [findings index](findings/README.md); [provider map](provider-compliance.md); [references](references.md); R00 §8 |
| 2026-12-01 | G0 approved: license B, platforms A-019, provider list (OpenAI, Anthropic, Gemini, Ollama, OpenRouter), Anthropic all levels equal, G1 order 001-009 | [G0 report](../quality/g0-report.md); [assumptions](../assumptions.md) A-016/A-024/A-025 |
| 2026-12-01 | CR-001: added feature 024 provider playbooks; R03a researched Kimi/Z.ai/Antigravity. Kimi API+CLI/ACP documented; Z.ai web ToS-prohibited; Antigravity ACP/headless only | [R03a](findings/R03a-kimi-zai-antigravity.md); [playbooks](../plan/providers/README.md) |
| 2026-12-01 | R03b analyzed OmniRoute@cc595e5 (MIT, read-only): Kimi web Connect-RPC token capture, Kimi Code device flow, Z.ai web JWT, ChatGPT cookie→storageState, Claude web cookie/org/Cloudflare, Claude Code setup-token, Antigravity projectId/Cloud Code | [R03b](findings/R03b-omniroute-analysis.md) |
| Next | CR-001 delta review; M0 records the test baseline | Pending |

## 11. Out of scope

No architecture finalization, no data-model design, no feature acceptance criteria, no
implementation tasks, and no provider credentials. Those belong to Phases 1–4 and are blocked by
their gates.
