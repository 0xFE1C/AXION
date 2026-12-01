# Test Strategy

Status: **Draft for G3 approval** · Last updated: 2026-12-01
Related: [backlog](../backlog.json), [traceability](traceability.md), [delivery plan](../plan/delivery-plan.md).

## 1. Principles

- Every acceptance criterion has a named test; every test names the AC it verifies. The per-AC plan is
  [`test-plan.json`](test-plan.json) / [`test-plan.md`](test-plan.md); completion evidence goes to
  [`evidence-ledger.jsonl`](evidence-ledger.jsonl).
- Determinism first: recorded fixtures, a mock provider, and replayable sessions.
- Test the fallback, not only the preferred path; every "path when blocked" has a test.
- Platform parity: Windows, macOS, and Linux are first-class; a missing platform is a release blocker.
- Secrets never appear in tests, logs, snapshots, or evidence.

## 2. Layers

| Layer | Scope | Examples | Gate |
| --- | --- | --- | --- |
| Unit | Pure domain logic | Token counting, permission evaluation, event encoding, template evaluation | every commit |
| Contract | Ports and protocols | Provider adapters vs fixtures, MCP 2025-11-25 + 2026-07-28, ACP v1, capability file, shim rules | every commit |
| Integration | Cross-crate behavior | Agent loop + mock provider + tools; storage crash recovery; keychain mock; rotation | every PR |
| End-to-end | User journeys | Onboarding with Ollama; chat with three providers; network pull + queue; browser flow; Android tap | per milestone |
| UI snapshot | Rendering | Every screen in 9 themes, System Sync in light/dark, 11 locales, font scaling, RTL | every PR |
| Performance | Budgets | Cold start, idle memory, 10k scroll, 24 fps/720p, input <100 ms, search <200 ms | nightly + milestone |
| Security | Abuse cases | Sandbox escape suite, prompt-injection fixtures, secret scans, kill-switch timing | nightly + M2/M4 |
| Accessibility | Usability | Keyboard traversal, screen-reader labels, WCAG AA contrast per theme | every PR |

## 3. Fixtures and determinism

- Provider fixtures: recorded request/stream pairs per adapter and per ladder level; fuzzed chunk
  splits for SSE parsers; a deterministic mock provider for e2e.
- Storage fixtures: empty, small, 100k-message, and corrupted-segment databases; forced-kill tests.
- Tool fixtures: local MCP server, malicious server, ACP agent stub, hung tool, oversized output.
- Browser/device fixtures: recorded screencast frames, layout snapshots, UI hierarchy XML, logcat.
- Replay: a recorded session replays to identical normalized events; divergence quarantines the
  fixture and files an issue.
- Fixture hygiene: synthetic data only; no real credentials or personal data; redact URLs if needed.

## 4. Traceability

- `backlog.json` is the source: 97 requirements, 133 ACs, 115 tasks.
- `quality/traceability.md` is generated from it and must show REQ -> AC -> TASK.
- CI fails on an orphan requirement, an AC with no test, or a task with no requirement.
- The M0 `xtask traceability` replaces the Python generator; until then the script is authoritative.

## 5. CI gates

| Gate | Command | Notes |
| --- | --- | --- |
| Format | `cargo fmt --check` | all crates |
| Lints | `cargo clippy --workspace --all-targets -- -D warnings` | workspace lints deny unsafe/unwrap |
| Tests | `cargo test --workspace` | unit + contract + integration |
| Licenses | `cargo deny check` | includes LicenseRef-Slint handling |
| Advisories | `cargo audit` | RustSec |
| SDD | `python3 scripts/validate_specs.py` | backlog, ACs, links, traceability |
| UI snapshots | snapshot harness | 9 themes x 11 locales |
| Connectivity | per-level contracts | at least one green level per listed provider at release |
| Performance | benchmark suite | budgets below |

The matrix runs on Windows, macOS, and Linux. CI history and artifacts are the evidence for G5/G6.

## 6. Performance budgets

| Budget | Target | Test |
| --- | --- | --- |
| Cold start to interactive shell | < 1.5 s | startup benchmark |
| Idle memory, no runtime | < 250 MB | process measurement |
| 10k-message scroll | reference frame budget (target 60 fps) | S-01 |
| Streamed frames | >= 24 fps at 720p | S-02/S-03 |
| Input latency | < 100 ms | S-03 |
| Search at 100k messages | < 200 ms p95 | storage fixture |
| Theme switch | < 100 ms | UI timing test |
| Ladder fallback decision | < 2 s | forced-failure test |
| Kill switch | <= 1 s | S-06/desktop test |

Reference hardware is open decision #7; budgets are not claimed until it is fixed.

## 7. Current state and gaps

- `cargo check --workspace` passes with 0 warnings (2026-12-01).
- The test suite has **not** been run during SDD authoring (A-023); M0 records the baseline.
- The transcript is not virtualized yet (R05), so the 10k-scroll test does not exist.
- No snapshot harness was found; it is an M0 deliverable.
- Provider, MCP, browser, and device fixtures are planned but not recorded. Shim fixtures are removed with L6 (ADR-0026).
