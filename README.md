# AXION

AXION is an open-source, cross-platform desktop AI workbench written in Rust, with a Slint UI and
redb local storage. The AI calls real tools — files, shell, git, browser, Android/iOS runtimes,
documents, MCP servers, skills — under explicit, user-controlled permissions.

**Status: Phase 0 (Research) in progress. The SDD is drafted through Phase 1–4 artifacts; no
production feature work starts before G3.** See the gate table in [AGENTS.md](AGENTS.md).

## Spec-Driven Development

The authoritative build contract is the [`.specs/`](.specs/README.md) folder. Start at
[.specs/README.md](.specs/README.md).

| Artifact | What it answers |
| --- | --- |
| [.specs/backlog.json](.specs/backlog.json) | 23 features, 97 requirements, 132 acceptance criteria, 115 tasks, gates, dependencies |
| [.specs/plan/delivery-plan.md](.specs/plan/delivery-plan.md) | What will be built, in what order, with exit criteria |
| [.specs/plan/architecture.md](.specs/plan/architecture.md) | How the system is shaped (ports, crates, threading, storage) |
| [.specs/features/README.md](.specs/features/README.md) | Feature catalog 001–023 with links to each `spec.md` |
| [.specs/process/playbook.md](.specs/process/playbook.md) | How an agent executes a task, gate, or release |
| [.specs/research/research-plan.md](.specs/research/research-plan.md) | Phase 0 coverage and current research status |

Validate the SDD with `python3 scripts/validate_specs.py`.

## Start here

| Document | Purpose |
| --- | --- |
| [AGENTS.md](AGENTS.md) | Operating instructions for coding agents |
| [.specs/constitution.md](.specs/constitution.md) | Permanent rules (Articles I–VIII) |
| [.specs/product/seed-package.md](.specs/product/seed-package.md) | Governing product and process spec |
| [.specs/research/research-plan.md](.specs/research/research-plan.md) | Phase 0 plan and coverage |
| [.specs/assumptions.md](.specs/assumptions.md) | Assumptions register |
| [docs/research/](docs/research/) | Prior research inputs (Indonesian, 2026-11-30) |

## Build

```bash
cargo check --workspace
cargo test --workspace
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
```

Known baseline (2026-12-01): `cargo check --workspace` passes with 0 warnings in ~33 s on Linux
x86_64, rustc 1.100.0. Test state is not yet recorded; see
[.specs/research/findings/R00-baseline-audit.md](.specs/research/findings/R00-baseline-audit.md).

## License

Apache-2.0, provisionally accepted with Slint under the Royalty-free 2.0 license (attribution via
`AboutSlint`, no embedded use, no API exposure). See
[ADR-0001](.specs/decisions/ADR-0001-license.md); ratification is a G0 item. Do not publish release
artifacts before that decision is recorded in writing.

Repository: <https://github.com/0xFE1C/AXION>
