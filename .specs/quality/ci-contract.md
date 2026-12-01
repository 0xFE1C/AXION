# CI Contract

Status: Contract for the M0-03 workflow. The workflow itself is implemented at M0; this document
fixes the required jobs, commands, artifacts, and failure policy so the SDD and CI cannot drift.

## 1. Jobs

| Job | Command | Required | Artifact |
| --- | --- | --- | --- |
| format | `cargo fmt --check` | yes | — |
| clippy | `cargo clippy --workspace --all-targets -- -D warnings` | yes | clippy log |
| test-linux | `cargo test --workspace` | yes | test report |
| test-windows | `cargo test --workspace` | yes | test report |
| test-macos | `cargo test --workspace` | yes | test report |
| sdd | `python3 scripts/validate_specs.py` | yes | validator log |
| test-plan | AC coverage check (inside validator) | yes | coverage log |
| evidence | ledger JSON shape check (inside validator) | yes | ledger log |
| licenses | `cargo deny check` | yes | deny log |
| advisories | `cargo audit` | yes | audit log |
| ui-snapshots | snapshot harness (M0-05) | yes after M0 | snapshots |
| perf-smoke | startup/scroll smoke (M0-06) | yes after M0 | perf log |
| connectivity | recorded fixtures (M0-08) | yes after M0 | fixture report |

## 2. Rules

- The matrix runs on Ubuntu, Windows, and macOS with the pinned toolchain (M0-01).
- No job may skip a failing gate with `continue-on-error`; flaky tests are quarantined with an issue.
- No secrets are available to PR jobs; provider fixtures are synthetic or recorded without tokens.
- Test and snapshot artifacts are uploaded and linked from the evidence ledger.
- A `DONE` task requires a green job run on the commit recorded in the ledger.

## 3. Failure policy

- A red gate blocks merge; the owner is not asked to waive it.
- A base-branch failure is investigated before a PR is declared red; do not "fix" inherited failures
  inside an unrelated PR.
- The release gate additionally requires every release-blocking provider to have one green level
  (S-09) and the G6 checklist.