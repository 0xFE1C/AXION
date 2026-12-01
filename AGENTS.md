# AXION — Agent Operating Instructions

Entry point for every coding agent working in this repository. Subordinate to
[`.specs/constitution.md`](.specs/constitution.md); when the two disagree, the
constitution wins. The governing product and process specification is
[`.specs/product/seed-package.md`](.specs/product/seed-package.md).

## Read order

1. [`.specs/README.md`](.specs/README.md) — SDD entry point: read order, status, gates, work rules.
2. [`.specs/constitution.md`](.specs/constitution.md) — permanent rules (Articles I–VIII).
3. [`.specs/product/seed-package.md`](.specs/product/seed-package.md) — mission, ladder, phases, templates.
4. [`.specs/assumptions.md`](.specs/assumptions.md) — recorded assumptions; never silently contradict one.
5. [`.specs/backlog.json`](.specs/backlog.json) — machine-readable features, requirements, ACs, tasks, gates.
6. [`.specs/plan/delivery-plan.md`](.specs/plan/delivery-plan.md) — what will be built, in what order.
7. [`.specs/process/handoff.md`](.specs/process/handoff.md) — current state and the ready-to-paste prompt.
8. [`.specs/plan/m0-tasks.md`](.specs/plan/m0-tasks.md) before any M0 code.
9. For any code change: feature `spec.md` → `plan.md` → `tasks.md` first, then the code.
10. Before claiming DONE: the AC test in [`.specs/quality/test-plan.md`](.specs/quality/test-plan.md) passes and a row is appended to [`.specs/quality/evidence-ledger.jsonl`](.specs/quality/evidence-ledger.jsonl).

## SDD contract

- `.specs/README.md` is the entry point; `.specs/backlog.json` is the task contract; each
  `.specs/features/NNN-*/` folder is the per-feature truth.
- **Work selection:** lowest incomplete milestone → feature whose dependencies are `DONE` → lowest
  `PENDING` task whose gate is approved. See [`.specs/plan/delivery-plan.md`](.specs/plan/delivery-plan.md) §5.
- **Validation:** `python3 scripts/validate_specs.py` must pass before committing spec changes.
- The owner directive (A-020) makes this SDD the authoritative reference for any implementing AI.

## Phase gates

| Phase | Output | Gate |
| --- | --- | --- |
| 0 Research | Findings, `references.md`, `provider-compliance.md`, ADR drafts | G0 |
| 1 Constitution and Spec | `constitution.md`, product docs, feature specs | G1 |
| 2 Clarify | Every `[NEEDS CLARIFICATION]` resolved or deferred | G2 |
| 3 Plan | Architecture, data model, contracts, ADRs, spikes, test strategy, threat model | G3 |
| 4 Tasks | Ordered, traceable task lists and milestones | G4 |
| 5 Implement | One milestone at a time, test-first where practical | G5 per milestone |
| 6 Verify and release | Traceability, security review, packaging | G6 |

At every gate: stop, publish a Gate Report (seed §8.5), and wait for written
product-owner approval. **No production code before G3.** Throwaway experiments
live in `spikes/` and are never imported by production crates.

## Always-on rules

- **Spec first.** Behavior changes edit spec → plan → tasks → code in one reviewable change.
  Specs state WHAT and WHY; plans state HOW. If code and spec disagree, the spec wins.
- **Evidence over memory.** Every non-trivial claim cites `repo@commit`, file path, or URL with
  an access date. Never fabricate tests, benchmarks, or sources.
- **Honest reporting.** Failures, unknowns, and skipped checks are reported plainly.
- **No dead ends.** Every user-visible failure offers a next in-app action; a disabled control
  states its reason and a path forward. Any "cannot" requires the §8.7 blocked-report block.
- **Rust hygiene.** `thiserror` in libraries; no `unwrap`/`expect` outside tests; structured
  `tracing` with automatic secret redaction. Workspace lints already deny `unsafe_code`,
  `unwrap_used`, `expect_used`, `todo`, `unimplemented`.
- **Threading.** Slint on the main thread; tokio off-thread; UI updates only via
  `slint::invoke_from_event_loop`; the UI thread never blocks.
- **Ports and adapters.** Every external effect sits behind a trait with at least two
  implementations (preferred + boring fallback); the core crate has no UI or I/O dependencies.
- **Secrets.** OS keychain only; never in redb, logs, tests, transcripts, or screenshots.
- **Process.** Conventional commits; small PRs; every commit references a task ID.

## Commands

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check      # deny.toml not yet added (see assumptions)
cargo audit           # not yet added
python3 scripts/validate_specs.py   # SDD backlog, specs, traceability, links
```

`scripts/validate_sdd.py` is **legacy**: it validates a removed `.agent/specs` tree and a
missing `SDD.md`. Do not treat it as the source of truth (assumption A-004). The traceability
replacement (`xtask`) is scheduled for M0.

## Repository map

```
crates/     Rust workspace: core, storage, providers, codegraph, runtime-*, app
ui/         Slint components, views, theme globals
assets/     branding, icons, images
docs/       research notes (prior Phase 0 inputs) and user/contributor docs
scripts/    legacy SDD validator
.specs/     governing SDD artifacts (this process)
target/     build output (ignored)
```

## Current phase

**Phase 0 (Research)** is in progress; G0 has not been submitted. The SDD is **drafted through
Phase 1–4 artifacts** (23 feature specs, backlog, architecture, delivery plan) under owner
directive A-020, but **no production feature code may start before G3 approval**. Reference clones
belong in `.references/` (git-ignored) and must be recorded in
[`.specs/research/references.md`](.specs/research/references.md) with commit and SPDX license.

## Language

Repository documentation and identifiers are written in English (matching the seed templates).
Conversation with the product owner is in Indonesian. `docs/research/*.md` are Indonesian
prior-research inputs and are consolidated into `.specs/research/findings/` during Phase 0.

## Blocked report (required any time something is declared unavailable)

```
Blocked: <capability>
Tried: <levels or workarounds, with evidence links>
Result: <what actually failed>
Ships instead: <the path that works>
User loses: <the delta>
Issue: <ID and fix plan>
```
