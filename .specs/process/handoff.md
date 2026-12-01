# Handoff — Start Here

Status: **SDD complete through G4; M0 ready but not started** (A-041). The repository is
`https://github.com/0xFE1C/AXION`; the working tree is the source of truth.

## 1. What is ready

- 24 features (021 is a removed tombstone), **100 requirements, 134 ACs, 116 tasks**.
- 26 ADRs, architecture, data model, contracts, test strategy, threat model, risk register.
- Per-AC test plan, evidence ledger, M0 PR-sized tasks, provider playbooks.
- G0–G4 approved; no test baseline yet; M0 starts only on explicit owner approval.

## 2. Read order (do not skip)

1. [`.specs/README.md`](../README.md) — gates, status, rules.
2. [`AGENTS.md`](../../AGENTS.md) — commands, blocked report, threading/security rules.
3. [`.specs/constitution.md`](../constitution.md) — Articles I–VIII.
4. [`.specs/assumptions.md`](../assumptions.md) — A-001…A-049.
5. [`.specs/backlog.json`](../backlog.json) — machine-readable features/REQs/ACs/tasks.
6. [`.specs/plan/delivery-plan.md`](../plan/delivery-plan.md) and [milestones.md](../plan/milestones.md).
7. The target feature's `spec.md` → `plan.md` → `tasks.md`.
8. [`.specs/plan/m0-tasks.md`](../plan/m0-tasks.md) before writing any M0 code.

## 3. First action

Run M0-01…M0-04 in order (see `plan/m0-tasks.md`). Do not start M1 until M0 exits:
CI green on three OSes, theme snapshots, crash recovery, S-01/S-07/S-08.

## 4. Work selection

Lowest incomplete milestone → feature whose dependencies are `DONE` → lowest `PENDING` task whose
gate is approved. A task is `DONE` only with a passing command and a row in
[`quality/evidence-ledger.jsonl`](../quality/evidence-ledger.jsonl). Split umbrella tasks into
PR-sized work while keeping the REQ/AC traces.

## 5. Hard prohibitions

- **No L6/L7**: the shim and browser transport are removed permanently (ADR-0026). Do not add
  cookie/localStorage/storageState capture or a web transport without a new accepted ADR.
- No secrets in logs, tests, transcripts, screenshots, or the ledger; keychain only.
- No `unwrap`/`expect` outside tests; no `unsafe`; no blocking the UI thread.
- No "not supported" without the AGENTS.md blocked report.
- No fabricated test results, benchmarks, or provider-green claims.

## 6. What to verify before claiming done

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- `python3 scripts/validate_specs.py` (features, ACs, test-plan coverage, playbooks, ledger).
- The AC's named test passes; evidence is attached; the ledger row is appended.
- Provider claims require S-09 evidence; playbooks are documented-only until then.

## 7. Ready-to-paste prompt

The full brief is in [`start-m0-prompt.md`](start-m0-prompt.md). Paste that file into the next AI session.

```text
You are implementing AXION. Read, in order:
.specs/README.md, AGENTS.md, .specs/constitution.md, .specs/assumptions.md,
.specs/backlog.json, .specs/plan/delivery-plan.md, .specs/plan/milestones.md,
.specs/plan/m0-tasks.md, and the target feature's spec/plan/tasks.

Rules:
- M0 starts only with explicit owner approval. First run the full test baseline (M0-04) and record it.
- Work selection: lowest incomplete milestone -> feature with dependencies DONE -> lowest PENDING task whose gate is approved.
- L6/L7 and cookie/localStorage/storageState capture are removed permanently (ADR-0026). Never reintroduce without a new accepted ADR.
- Specs win over code. Change spec -> plan -> tasks -> code in one reviewable PR.
- A task is DONE only with a passing command and a row in .specs/quality/evidence-ledger.jsonl.
- Run python3 scripts/validate_specs.py before committing spec changes.
- No secrets, no unwrap/expect outside tests, no UI-thread blocking, no fabricated claims.
- Any blocked capability requires the AGENTS.md blocked-report block.
```
