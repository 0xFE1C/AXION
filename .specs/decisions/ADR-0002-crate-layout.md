# ADR-0002 — Workspace Crate Layout and Dependency Rules

Status: **Accepted (G3, 2026-12-01)** (draft; final decision at G3) · Date: 2026-12-01 · Deciders: engineering

## Context and decision drivers

The seed defines a ~25-crate workspace with strict boundaries and a `core` crate that has **no UI
or I/O dependencies** (seed §1.8, §5.1; constitution Article II.1/II.3/II.6). The repository has
9 crates and the dependency direction is inverted (evidence: audit `R00` §3.1):

```
axion-core → providers, storage, browser, desktop, mobile, office, codegraph
axion-providers → storage
axion-codegraph → storage + redb
axion-app → everything + slint (valid composition root)
```

Consequences of the current shape:

- Ports cannot be faked cleanly; the core cannot be tested without adapter crates.
- `axion-core` transitively depends on `redb`, violating "core has no I/O".
- The UI lives inside `axion-app`; there is no `axion-ui` boundary.
- Adapter crates are coupled to a concrete storage adapter (`axion-providers → axion-storage`).

Drivers: testability, constitution compliance, incremental delivery under gates, avoiding a
big-bang rewrite, and keeping the 35 existing test functions meaningful.

## Options considered

| Option | Approach | Assessment |
| --- | --- | --- |
| A | Big-bang restructure to the full ~25-crate target now | Rejected: high risk, no gate allows production refactoring yet, tests have not been executed, and it blocks Phase 0 |
| B (recommended) | Incremental extraction with dependency inversion, one boundary per PR, tests green before/after | Chosen as the working proposal |
| C | Keep 9 crates and document deviations | Acceptable only as a transitional state; violates Article II.1/II.3 long-term |

## Decision (proposed)

Adopt **Option B**, staged after G3 approval:

1. **Freeze behavior with evidence.** Run `cargo test --workspace`, `fmt`, `clippy` and record the
   baseline. No extraction before the baseline is green or the failures are triaged.
2. **Extract `axion-ui`.** Move Slint views, components, theme, and view-models out of
   `axion-app`; `axion-app` stays as the binary/composition root. The UI depends on core
   abstractions only (Article II.1).
3. **Invert core → adapters.** Define port traits in `axion-core` (store, provider, keychain,
   code, browser, device surface, documents) and move orchestration that requires concrete
   adapters into application-service crates (`axion-agent`, `axion-tools`) or into adapters.
   `axion-core` must not import any `axion-runtime-*`, `axion-storage`, or `redb`.
4. **Remove `providers → storage`.** Providers depend on keychain/token ports and core types, not
   on the redb adapter.
5. **Split runtimes.** `axion-runtime-mobile` → `axion-android` + `axion-ios`; browser/device
   frame transport → `axion-surface`; desktop safety → `axion-sandbox`.
6. **Add missing crates when their feature starts** (auth, shim, adapters, agent, tools, mcp/acp,
   android/ios, docs, code, skills, automation, voice, update, telemetry).
7. **Enforce the rule in CI:** `cargo tree -p axion-core --edges normal` must not contain
   `slint`, `redb`, or any adapter crate. CI fails otherwise.

## Current → target mapping

| Current crate | Target | Disposition |
| --- | --- | --- |
| `axion-app` | `axion-app` + `axion-ui` | Split: binary/composition root vs presentation |
| `axion-core` | `axion-core` (+ future `axion-agent`, `axion-tools`) | Keep domain/ports; extract adapter orchestration |
| `axion-storage` | `axion-store` | Rename at a stable point; keep adapter |
| `axion-providers` | `axion-providers` | Keep; remove storage dependency |
| `axion-codegraph` | `axion-code` | Rename/expand (LSP, symbol graph, CPG) |
| `axion-runtime-browser` | `axion-browser` + `axion-surface` | Split CDP/compositor vs shared frame surface |
| `axion-runtime-desktop` | `axion-sandbox` + surface desktop bits | Split safety/a11y |
| `axion-runtime-mobile` | `axion-android` + `axion-ios` + `axion-surface` | Split by platform |
| `axion-runtime-office` | `axion-docs` | Rename/expand |
| — | `axion-auth`, `axion-shim`, `axion-adapters`, `axion-agent`, `axion-tools`, `axion-mcp`, `axion-acp`, `axion-sandbox`, `axion-surface`, `axion-skills`, `axion-automation`, `axion-voice`, `axion-update`, `axion-telemetry` | Add when the owning feature starts |

## Fallback if the decision fails

Keep the current 9-crate layout, document the deviations in this ADR, and enforce only the
absolute rule "no Slint in core". Revisit at M2 if port faking becomes a testing bottleneck.
A big-bang split remains rejected.

## Consequences

- Positive: testable ports, constitutional compliance, no gate violation, incremental reviews.
- Negative: several refactor PRs with no user-visible change; temporary duplicate boundaries
  during extraction.
- Follow-ups: add the CI dependency check in M0; update the crate table in `AGENTS.md` when new
  crates land.

## References

- Seed §1.8, §2.1, §5.1.
- `findings/R00-baseline-audit.md` §3.1 (measured dependency graph).
- `Cargo.toml` members and `crates/*/Cargo.toml` dependencies (2026-12-01).

## Stage 1 execution record (M0-09, 2026-12-01)

- Extracted `crates/axion-ui` (Slint build, `ui/` compilation, bundled gettext translations, raster asset hydration, appearance helpers) depending strictly on `axion-core`, `slint`, and `image`.
- Extracted adapter-coupled orchestration modules into transitional `crates/axion-services` and inverted `axion-storage -> axion-core` for canonical domain enums (`ThemeMode`, `PermissionTier`, `ExecutionMode`, `ReasoningEffort`, `ApprovalStatus`, `IdBytes`, `Hash32`, `TimestampMs`).
- Added hexagonal port traits (`StorePort`, `SecretPort`, `ProviderPort`, `RuntimePort`) in `axion-core::ports`; `cargo tree -p axion-core --edges normal` now contains only `serde` and `thiserror` (zero `slint`, `redb`, `tokio`, `reqwest`, or adapter crates).
- Enabled `[lints] workspace = true` in `crates/axion-app` now that `slint::include_modules!()` is isolated in `crates/axion-ui`.
- Added the `core-boundary` CI job in `.github/workflows/ci.yml`; before/after graphs recorded in `.specs/quality/evidence/m0-09-deps-before.txt` and `.specs/quality/evidence/m0-09-deps-after.txt`.
