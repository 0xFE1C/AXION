# Test Strategy

Status: Draft placeholder (Phase 3, before G3) · Seed §1.8/§2.5/Article V

## Layers

- **Unit:** domain logic, parsers, event model, permission evaluation.
- **Contract:** per provider adapter against recorded fixtures; per ladder level; MCP/ACP.
- **Integration:** storage crash recovery, agent loop with a mock provider, tool execution.
- **End-to-end:** scripted user journeys on each OS; network-pull and degradation scenarios.
- **UI snapshot:** every screen in all nine themes (including System Sync under light and dark OS
  schemes).
- **Performance:** cold start, idle memory, 10k-message scroll, 24 fps/720p streamed frames.
- **Accessibility:** keyboard reachability, screen-reader labels, WCAG AA contrast per theme.
- **Deterministic replay:** recorded sessions reproduce identical normalized events.

## CI gates (all required, three-OS matrix)

`cargo fmt --check` · `cargo clippy -D warnings` · `cargo test` · `cargo-deny` · `cargo-audit` ·
UI snapshots · connectivity contracts · traceability check.

## Baseline (2026-12-01)

27 integration-test files with 35 `#[test]` functions exist but have **not** been executed in this
session. The first M0 task is to record a green baseline before any refactor (ADR-0002). The
transcript is currently not virtualized (`R05`), so the 10k-message budget has no passing test yet.
