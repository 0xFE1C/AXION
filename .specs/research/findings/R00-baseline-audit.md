# R00 — Baseline Audit (local evidence)

Date: 2026-12-01 · Method: direct filesystem inspection, `cargo check`, metadata counts.
Commit: n/a — the workspace is **not a git repository** (assumption A-003). Every claim below is
reproducible from the paths and commands cited.

## 1. Environment

| Item | Value |
| --- | --- |
| OS / arch | Linux x86_64 |
| rustc | 1.100.0 (0ef1bc386 2026-11-09), Arch package |
| cargo | 1.100.0 (3acc79c0c 2026-11-05), Arch package |
| Edition / resolver | 2024 / `resolver = "3"` (`Cargo.toml`) |
| Workspace version | 1.0.0 |
| Workspace license | `Apache-2.0` (ratified at G0, A-002) |
| Toolchain pin | **missing** `rust-toolchain.toml` |

## 2. Build evidence

`cargo check --workspace` (dev profile) completed **exit code 0** in **33.32 s**, with **0
warnings** (grep for `warning` returned no matches). All nine members type-check, including
`axion-app` with Slint 1.19.1 and its winit/femtovg/software renderers.

Deferred by owner instruction (2026-12-01): `cargo test`, `cargo fmt --check`, `cargo clippy`,
`cargo deny`, and `cargo audit` are M0 work. No green test claim is made in this audit, and no test
run is required for the SDD deliverable.

## 3. Workspace inventory

| Crate | Rust files | Lines | Integration tests | Notes |
| --- | ---: | ---: | --- | --- |
| `axion-app` | 16 | 2,350 | 10 | Slint shell, boot bridge, appearance, assets, translations |
| `axion-core` | 19 | 3,980 | 6 | boot, context, DAG, teams, MCP, permissions, worktree, automations |
| `axion-storage` | 7 | 2,824 | 1 | redb schema, migrations, codec, savepoint |
| `axion-providers` | 12 | 3,032 | 3 | OpenAI Chat/Responses, Anthropic, Gemini, SSE, IR, keychain, gateway |
| `axion-codegraph` | 4 | 736 | 1 | tree-sitter indexer/parser |
| `axion-runtime-browser` | 6 | 846 | 2 | CDP, compositor, element picker |
| `axion-runtime-desktop` | 4 | 532 | 1 | safety, accessibility |
| `axion-runtime-mobile` | 5 | 791 | 2 | Android device/AVD, iOS cross-platform |
| `axion-runtime-office` | 5 | 636 | 1 | xlsx, analytics, publishing |
| **Total** | **78** | **15,727** | **27 files / 35 `#[test]` fns** | |

## 3.1 Dependency graph (measured)

From `crates/*/Cargo.toml`:

- `axion-core` → `axion-providers`, `axion-storage`, `axion-runtime-browser`,
  `axion-runtime-desktop`, `axion-runtime-mobile`, `axion-runtime-office`, `axion-codegraph`.
  **This violates the seed's "core has no UI or I/O dependencies"** (seed §1.8, Art. II.1/II.3):
  the domain crate depends on every adapter, including `redb` transitively through storage and
  codegraph.
- `axion-providers` → `axion-storage` (adapter coupled to a concrete storage adapter).
- `axion-codegraph` → `axion-storage` + `redb` directly.
- `axion-app` → all runtimes + core + providers + storage + Slint (valid as composition root).

The direction of dependencies is adapter-inward rather than ports-outward. ADR-0002 draft records
the options and a staged inversion; no refactor is performed in Phase 0.

## 4. UI inventory

- **21 `.slint` files / 7,331 lines.**
- Windows: `SplashWindow`, `OnboardingWindow`, `SettingsWindow`, `AppWindow`,
  `ComponentKitShowcase`.
- Views: `HomeView`, `WorkbenchView`, `MissionControlView`, `OnboardingView`, `SettingsView`.
- Components (12): action area, button, composer, context-health pill, language picker, modal
  guard, permission shield, pill, sidebar, theme card, titlebar, component kit.
- **Themes:** 8 palettes (Obsidian Dark, Crisp Light, Nord Frost, Aurora Violet, Emerald Terminal,
  Ember Dusk, Paper Sand, Sakura Rose) plus **System Sync** as palette index `-1` → nine themes
  confirmed (A-008). `ui/theme.slint` animates palette changes over 320 ms.
- **Locales:** `ar, de, es, fr, id, ja, ko, pt-BR, ru, zh-CN, zh-TW` (11), exceeding the seed's
  launch pair (A-007).

## 5. Feature surface indicated by tests and modules

The repository is materially beyond "Slint UI shell" (A-001). Test files indicate prior work on:

- Agent teams + shared blackboard; context virtualization; durable DAG + git worktree recovery;
  end-to-end soak/recovery; extensibility/automations; MCP client (`axion-core`).
- Provider stream adapters for OpenAI Chat, OpenAI Responses, Anthropic Messages, Gemini
  (`axion-providers`).
- Browser compositing and element-picker source maps (`axion-runtime-browser`).
- Desktop safety and accessibility (`axion-runtime-desktop`).
- Android AVD and iOS cross-platform paths (`axion-runtime-mobile`).
- Office pipeline (`axion-runtime-office`), codegraph engine, storage contract.
- Shell/onboarding/settings/mission-control/responsive/split-pane/theme/startup benchmark
  (`axion-app`).

These names describe intent, not pass state. The tests have not been executed in this session.

## 6. Gap analysis against the seed layout

| Seed item (§2.1/§5.1) | Present? | Note |
| --- | --- | --- |
| `.specs/` SDD tree | Yes (created 2026-12-01) | constitution, assumptions, product, research, decisions, features, quality |
| `AGENTS.md` | Yes (created 2026-12-01) | Points to constitution |
| `README.md`, `LICENSE`, `CONTRIBUTING.md`, `SECURITY.md`, `THIRD_PARTY_NOTICES.md` | **No** | License decision blocked at ADR-0001 |
| `rust-toolchain.toml`, `deny.toml`, `clippy.toml`, `rustfmt.toml` | **No** | CI gates cannot pass yet |
| `.github/` CI (3-OS matrix) | **No** | M0 work |
| `crates/` target crates | Partial (9 of ~25) | Missing: ui, auth, shim, adapters, agent, tools, mcp/acp, sandbox, surface, android, ios, docs, skills, automation, voice, update, telemetry |
| `ui/` | Yes | 21 files |
| `spikes/`, `xtask/`, top-level `tests/` | **No** | Spikes at G3; xtask in M0 |
| `.references/` | **No** | Created on first clone; git-ignored now |
| `docs/` | Partial | Research only; user/contributor docs missing |
| `assets/` | Yes | Branding, icons, images |

Legacy artifacts: `scripts/validate_sdd.py` expects a removed `.agent/specs` tree and `SDD.md`
(A-004); `docs/research/02` links to the same removed contracts (A-011). Both are retained but
must not be treated as gates.

## 7. Risks derived from the baseline

1. **License (critical).** `Apache-2.0` with Slint 1.19.1 is unverified. If the chosen Slint
   option is GPL-3.0, the declared workspace license is wrong; if royalty-free/commercial, its
   terms must be recorded in ADR-0001 before any release artifact.
2. **No version control.** No commits, no task-ID traceability, no diff review. `git init` is
   proposed at G0 (A-003).
3. **Stale binaries.** `target/` may be out of date; never use an existing `axion-app` binary as
   UI evidence (A-014).
4. **Crate-layout drift.** Nine crates vs a target of roughly 25; extraction/migration must be
   sequenced (A-013, ADR-0002).
5. **Unverified test state.** 35 test functions exist; zero were executed in this audit.
6. **Locale surface.** 11 locales need UI string QA if kept (A-007, open decision #12).
7. **Toolchain drift.** No `rust-toolchain.toml`; CI and developers can diverge (A-010).
8. **Layer inversion.** `axion-core` depends on every adapter crate, so ports cannot be faked
   cleanly and the "core has no I/O" rule is violated (A-001, ADR-0002). This is the largest
   architectural debt found.

## 8. Correctness defects found by Phase 0 research

These are evidence-backed defects in the current baseline. None is fixed in Phase 0; each becomes a
task under the owning feature after G3.

| Area | Defect | Finding |
| --- | --- | --- |
| MCP client | Declares 2025-03-26, no `_meta`, no SSE, no response correlation, trusts `readOnlyHint`, no timeout | R04 |
| Codegraph | Call edges broadcast by bare symbol name; stale edges never deleted; full re-read/hash each run | R12 |
| Browser | Compositor primary is Wry, but CDP/picker code assumes CDP; no screencast/input/AX | R06 |
| Android | Windows hypervisor always reported as WHPX; no provisioning/license/checksum/QR | R07 |
| iOS | No Xcode detection; blocking std::process; fabricated cloud adapter id | R08 |
| Safety | Kill switch flips an `AtomicBool`, times a store call, never terminates a tree | R09 |
| Storage | No backup before migration; restore swallows errors; double postcode decode | R10 |
| Transcript | Eager `for` in `Flickable`, not virtualized | R05 |

## 9. Immediate evidence to collect

- [ ] M0: run `cargo test --workspace` and record pass/fail per crate (deferred during SDD authoring).
- [ ] Run `cargo fmt --check` and `cargo clippy --workspace --all-targets -D warnings`.
- [ ] Capture the UI baseline (Home, Onboarding, Settings, Workbench, Mission Control) after a
      fresh debug build; do not use `target/release` artifacts.
- [ ] `git init` + first commit once the owner approves (A-003).
- [ ] Add `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, and CI skeleton (M0).
