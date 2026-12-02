# Handoff — Start Here

Status: **Gate G6 Approved (2026-12-02) — All 12 Milestones (M0–M11) & 23/23 Active Features DONE** (134/134 ACs passing, 180/180 tests green on 3 OSes, 0 RustSec CVEs, 0 `cargo-deny` violations, 8/8 baseline R00 GitHub issues closed). The repository is `https://github.com/0xFE1C/AXION`; the working tree is the source of truth.

## 1. Current Release State

- **23/23 active features DONE** (`021` is a permanently removed tombstone per `ADR-0026`), **100 requirements, 134/134 ACs passing, 116 tasks DONE**.
- **All 7 gates (`G0`–`G6`) approved in writing** by the Product Owner ([G6 Release Report](../quality/g6-release-report.md)).
- **3-OS CI (`ci.yml`)** green across Linux, macOS, and Windows (Run `46886933727`, 9/9 jobs).
- **Public signed release gate (`REQ-020-01` §8):** Production signing secrets (`WINDOWS_SIGN_CERT_PFX`, `APPLE_SIGN_CERT_P12`, `APPLE_NOTARY_KEY`, `AXION_UPDATE_SIGNING_KEY_PKCS8`) are not yet provisioned; `.github/workflows/release.yml` ships clearly labeled `UNSIGNED-INTERNAL-ONLY` internal RC artifacts + deterministic CycloneDX 1.5 SBOM and blocks public `v*` tag releases until certificates are provisioned.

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
