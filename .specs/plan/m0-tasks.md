# M0 Foundations — PR-Sized Task Breakdown

Status: **Ready to execute** — starts only on an explicit owner instruction (A-041). M0 is the only
milestone where the test suite and builds are expected to run; no L6/L7 or cookie-web paths exist.
Each task is one reviewable PR with a conventional commit (`chore(m0-04): ...`) and a ledger row.

## 1. Task graph

```
M0-01 toolchain
  └─ M0-02 lint/format/deny
       ├─ M0-03 CI matrix
       │    └─ M0-04 baseline tests
       │         ├─ M0-05 theme snapshots
       │         ├─ M0-06 S-01 transcript virtualization
       │         ├─ M0-07 S-07 redb crash recovery
       │         ├─ M0-08 S-08 provider fixtures
       │         └─ M0-09 ADR-0002 stage 1 (axion-ui extraction)
       ├─ M0-10 AboutSlint attribution / notices
       └─ M0-11 legacy docs link cleanup
                └─ M0-12 M0 demo + G5 report (needs all)
```

## 2. Tasks

### M0-01 — Pin the toolchain

- **Goal:** reproducible builds on rustc 1.100.0 (edition 2024).
- **Files:** `rust-toolchain.toml` (channel, rustfmt, clippy).
- **Commands:** `rustc --version`, `cargo --version`.
- **Traces:** A-010, R00.
- **Evidence:** the file + version output in the ledger.
- **Depends on:** none.

### M0-02 — Format, lint, and dependency policy

- **Goal:** make the documented gates runnable.
- **Files:** `rustfmt.toml`, `clippy.toml`, `deny.toml` (allow `LicenseRef-Slint-Royalty-free-2.0`
  with a rationale), maybe `.cargo/config.toml`.
- **Commands:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo deny check`.
- **Traces:** AGENTS.md commands, ADR-0001, A-010.
- **Evidence:** clean commands or a justified allowlist.
- **Depends on:** M0-01.

### M0-03 — CI matrix

- **Goal:** Linux, Windows, macOS run the same gates.
- **Files:** `.github/workflows/ci.yml` (fmt, clippy, test, sdd validate, test-plan coverage,
  deny, audit; artifacts for test reports).
- **Commands:** the workflow itself; `python3 scripts/validate_specs.py`.
- **Traces:** seed §1.8, M0 exit.
- **Evidence:** workflow file + green run links.
- **Depends on:** M0-02.

### M0-04 — Baseline test run (first priority)

- **Goal:** replace "unverified" with a measured baseline.
- **Files:** `quality/baseline-test-report.md`; no broad refactors. File issues for failures.
- **Commands:** `cargo test --workspace`, `cargo fmt --check`, `cargo clippy ...`, per-crate runs.
- **Traces:** A-023, R00, R00 §8 defects.
- **Evidence:** per-crate pass/fail table + ledger rows; a green row only where tests pass.
- **Depends on:** M0-03.

### M0-05 — Theme snapshot harness

- **Goal:** nine themes + System Sync (light/dark) snapshot and contrast tests.
- **Files:** `tests/ui_snapshots/`, `crates/axion-app/tests/theme_snapshots.rs`.
- **Commands:** `cargo test -p axion-app theme`, contrast check.
- **Traces:** AC-001-02, AC-001-06, A-008.
- **Evidence:** snapshots + contrast report.
- **Depends on:** M0-04.

### M0-06 — S-01 transcript virtualization

- **Goal:** `ListView` in `ui/WorkbenchView.slint` for 10k messages; frame/memory measurement.
- **Files:** `ui/WorkbenchView.slint`, `tests/features/009-.../TST-009-01.rs`, S-01 result.
- **Commands:** `cargo test --workspace tst_009_01`.
- **Traces:** NFR-009-01, AC-009-01, R05, S-01.
- **Evidence:** frame histogram, memory trace, recording.
- **Depends on:** M0-04.

### M0-07 — S-07 redb crash recovery

- **Goal:** no committed turn lost; backup/restore on migration; 100k search fixture.
- **Files:** `crates/axion-storage/tests/`, fixtures, S-07 result.
- **Commands:** `cargo test -p axion-storage`.
- **Traces:** REQ-003-01/02, AC-003-01/02, R10, S-07.
- **Evidence:** crash matrix + recovery report.
- **Depends on:** M0-04.

### M0-08 — S-08 provider fixtures

- **Goal:** recorded fixtures for Chat Completions, Responses, Messages, Gemini; fuzzed SSE.
- **Files:** `tests/fixtures/providers/`, adapter tests, S-08 result.
- **Commands:** `cargo test -p axion-providers`.
- **Traces:** AC-004-03, AC-004-07/09, R02, S-08.
- **Evidence:** fixture index + fuzz report.
- **Depends on:** M0-04.

### M0-09 — ADR-0002 stage 1

- **Goal:** extract `axion-ui` from `axion-app`; enforce `axion-core` has no UI/redb/adapters.
- **Files:** `crates/axion-ui/`, `crates/axion-app/`, dependency CI check.
- **Commands:** `cargo tree -p axion-core`, `cargo test --workspace`.
- **Traces:** ADR-0002, A-013.
- **Evidence:** dependency graph before/after + green tests.
- **Depends on:** M0-04.

### M0-10 — AboutSlint attribution and notices

- **Goal:** satisfy ADR-0001 option B.
- **Files:** `ui/SplashWindow.slint` (AboutSlint), `THIRD_PARTY_NOTICES.md`, deny allowlist.
- **Commands:** UI snapshot; `cargo deny check`.
- **Traces:** ADR-0001, A-021.
- **Evidence:** screenshot + notices file.
- **Depends on:** M0-02.

### M0-11 — Legacy docs link cleanup

- **Goal:** zero broken relative links in `docs/research` (A-011).
- **Files:** `docs/research/01–04*.md`.
- **Commands:** `python3 scripts/validate_specs.py` (warnings should drop to 0).
- **Traces:** A-011.
- **Evidence:** validator output.
- **Depends on:** none (parallel).

### M0-12 — M0 demo and G5 report

- **Goal:** demonstrate the exit criteria and stop at the G5 gate.
- **Files:** `quality/g5-m0-report.md`, demo recording, ledger rows.
- **Commands:** full CI matrix + S-01/S-07/S-08 evidence.
- **Traces:** M0 exit criteria.
- **Evidence:** report + links.
- **Depends on:** all above.

## 3. M0 exit criteria (from milestones.md)

- CI green on Windows, macOS, Linux.
- Nine themes switch live; snapshots and contrast pass.
- Crash-recovery test passes.
- Baseline test report exists; failures are fixed or filed.
- S-01/S-07/S-08 results attached.

## 4. Rules

- One PR per task; one ledger row per completed task; no `DONE` without a passing command.
- Do not start M1 work inside M0 PRs.
- No L6/L7, no cookie/localStorage/storageState capture, no provider bundling without a license ADR.
- If a task is blocked, use the AGENTS.md blocked-report block and stop at the gate.
