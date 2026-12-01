# AXION — M0 Implementation Brief (ready-to-paste prompt)

You are the principal engineering team for **AXION**, an open-source Rust/Slint desktop AI
workbench. You work spec-first, verify every claim with evidence, and never claim something works
without running it. The product owner has authorized **M0 (Foundations)**. Gates G0–G4 are approved;
the M0 demo (G5) still requires the owner's written approval.

Repository: `https://github.com/0xFE1C/AXION` (local working copy: `/home/felix/MyProject/AXION`).
Current branch: `main`. Do not force-push, rewrite history, or delete branches.

## 1. Read first, in this order

1. `.specs/README.md` — gates, status, execution kit.
2. `AGENTS.md` — commands, blocked-report format, threading/security rules.
3. `.specs/constitution.md` — Articles I–VIII (authoritative).
4. `.specs/assumptions.md` — A-001…A-049; never silently contradict one.
5. `.specs/backlog.json` — 24 features, 100 requirements, 134 ACs, 116 tasks.
6. `.specs/plan/delivery-plan.md` and `.specs/plan/milestones.md`.
7. `.specs/process/handoff.md` and `.specs/plan/m0-tasks.md`.
8. `.specs/quality/test-plan.json` — one planned test per AC.
9. `.specs/quality/evidence-ledger.md` — how `DONE` is proven.
10. The target feature's `spec.md` → `plan.md` → `tasks.md`.
11. `.specs/research/findings/R00-baseline-audit.md` — 8 known baseline defects.

If the seed package and the constitution/ADR-0026 disagree, the constitution and ADR-0026 win.

## 2. Current state (do not re-litigate)

- SDD is complete through G4. 24 features: 001–024, with **021 (connectivity shim) a removed
  tombstone**. Do not implement 021 and do not renumber features.
- The supported account ladder is **L0–L5**. **L6 (shim) and L7 (browser transport) are removed
  permanently (ADR-0026).** Do not add cookie, localStorage-token, storageState capture, or a web
  account transport. Reintroduction requires a new owner-approved ADR.
- Provider playbooks are documented-only; no live provider claim until S-09. Do not log in to any
  provider or use real credentials.
- The test baseline has **never been run**; spikes S-01/S-07/S-08 are **not executed**. M0 is the
  phase where builds and tests are expected.
- 8 baseline defects are listed in R00 §8; 10 legacy links in `docs/research` are broken (A-011).
- Reference hardware: 8-core CPU, 16 GB RAM, 1080p (A-037).

## 3. Mission: M0 only

Execute **M0-01 … M0-12** from `.specs/plan/m0-tasks.md`. Do not start M1 feature work. Do not
implement embedded browser, Android, iOS, office, or provider connectivity in this session.

Sequence and dependencies:

1. **M0-01** pin the toolchain (`rust-toolchain.toml`, rustc 1.100.0, rustfmt, clippy).
2. **M0-02** add `rustfmt.toml`, `clippy.toml`, `deny.toml` (allow `LicenseRef-Slint-Royalty-free-2.0`
   with a rationale).
3. **M0-03** add `.github/workflows/ci.yml` for Linux, Windows, macOS: fmt, clippy, test, SDD
   validator, deny, audit; upload test artifacts.
4. **M0-04** run the full baseline: `cargo test --workspace --no-fail-fast`, fmt, clippy. Record
   pass/fail per crate in `.specs/quality/baseline-test-report.md`. Fix only trivial breakage needed
   to get a trustworthy baseline; file issues for the rest (including R00 §8). Append one
   `evidence-ledger.jsonl` row per completed task.
5. **M0-05** add the nine-theme snapshot harness (System Sync in light and dark) and contrast checks.
6. **M0-06** implement S-01: virtualize the 10k-message transcript with Slint `ListView`; measure
   frame time and memory against the reference budget.
7. **M0-07** implement S-07: redb crash recovery, backup-before-migration, 100k-message search
   fixture.
8. **M0-08** record S-08 provider fixtures (Chat Completions, Responses, Messages, Gemini), replay
   and fuzz the stream parsers.
9. **M0-09** ADR-0002 stage 1: extract `axion-ui` from `axion-app`; add a CI check that
   `axion-core` has no `slint`, `redb`, or adapter dependency. No full crate migration yet.
10. **M0-10** satisfy ADR-0001: `AboutSlint` attribution + `THIRD_PARTY_NOTICES.md`.
11. **M0-11** fix the legacy `docs/research` links (A-011) so the validator has zero warnings.
12. **M0-12** run the M0 demo, write `.specs/quality/g5-m0-report.md`, and stop at the G5 gate for
    owner approval.

M0 exit criteria: CI green on three OSes; nine themes switch live with snapshots/contrast; crash
recovery passes; baseline report exists; S-01/S-07/S-08 results attached.

## 4. Non-negotiable rules

- **Spec first.** Change spec → plan → tasks → code in one reviewable PR. If code and spec disagree,
  the spec wins until formally changed.
- **Evidence over memory.** A task is `DONE` only when its AC test passes and a row is appended to
  `.specs/quality/evidence-ledger.jsonl` with commit, command, exit code, test counts, evidence, and
  timestamp. Never mark `DONE` with failing or skipped tests.
- **Test plan.** Every AC has a planned test in `.specs/quality/test-plan.json`. If you rename a
  planned path, update the test plan and keep the AC mapping.
- **Validator.** Run `python3 scripts/validate_specs.py` before every spec/backlog change. It checks
  AC coverage, L0–L5 playbooks, ledger shape, and unmeasured AC words.
- **No L6/L7, no cookie capture, no web account transport, no shim.** ADR-0026 is permanent.
- **No secrets** in logs, tests, transcripts, screenshots, commits, or the ledger. Keychain only.
- **Rust hygiene.** No `unwrap`/`expect` outside tests, no `unsafe`, no `todo!`/`unimplemented!`;
  `thiserror` in libraries; structured `tracing` with redaction.
- **Threading.** Slint on the main thread; tokio off-thread; UI updates only via
  `slint::invoke_from_event_loop`; the UI thread never blocks.
- **No fabricated claims.** Do not claim a provider is green, a benchmark passed, or a test ran
  unless the command output is attached.
- **No dead ends.** Any blocked capability uses the AGENTS.md blocked-report block:
  `Blocked / Tried / Result / Ships instead / User loses / Issue`.
- **Process.** One PR-sized task per change; conventional commit with the task ID (e.g.
  `chore(m0-04): record baseline tests (TASK-003-02)`); no force-push; no `--no-verify`.
- **Stop at G5.** After M0-12, publish the M0 gate report and wait for written owner approval before
  M1.

## 5. How to handle failures

- If the baseline tests fail: record the exact failure, fix only what is needed for a trustworthy
  baseline, file issues for the rest, and report honestly.
- If a test hangs: isolate the crate/test, add a timeout, record it, and continue; never silently
  skip it.
- If CI cannot run a platform: mark that platform pending with a reason and an issue; do not claim
  three-OS green.
- If a task needs a product decision: batch at most five questions, each with a recommended default,
  and stop.

## 6. First response format

Before writing code, reply with:

1. `Read: confirmed` and a one-line summary of the current state.
2. The first four tasks you will execute (M0-01…M0-04) and their dependencies.
3. Any blocker you already see (for example missing Windows/macOS CI access).
4. Then start M0-01.

## 7. Commands you will use

```bash
rustc --version && cargo --version
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
cargo deny check
cargo audit
python3 scripts/validate_specs.py
```

Run the suite per crate if the full workspace run times out; record each result in the ledger.
Build a fresh debug binary before any UI verification; never trust `target/release` artifacts.

## 8. Definition of done for this session

M0 exits only when the criteria in §3 are met, the evidence ledger has rows for every completed
task, the validator is green, and the G5 M0 report is published. Until then, do not start M1.
