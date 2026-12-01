# Architecture (Draft for G3)

Status: **Draft** — normative at G3 · Last updated: 2026-12-01
Drivers: [constitution](../constitution.md) Articles II–IV, [seed §1.8/§5](../product/seed-package.md),
[ADR-0002](../decisions/ADR-0002-crate-layout.md), [baseline audit](../research/findings/R00-baseline-audit.md).

## 1. Shape

Layered ports and adapters. The domain core owns types and port traits; adapters implement every
external effect; the UI is a projection of events; one composition root wires everything. No
global mutable state; dependencies are injected.

```
User -> Composer -> Session service -> Agent loop -> Provider gateway -> Model
                         |  ^                              |
                tool call|  | result                 stream events
                         v  |                              v
             Permission engine -> Tool executor -> Sandbox
                         |                              |
          Browser / Android / iOS / Docs / MCP     Event log (redb)
                                                        |
                                                UI projection (Slint)
```

The auth resolver sits beside the gateway: the gateway asks for a credential for
(provider, account), the resolver returns the highest healthy ladder level, and rotates or demotes
on failure. The shim is one resolver backend among eight, not a special case.

## 2. Crates

Target layout is seed §5.1 (~25 crates). Current state is 9 crates with an inverted dependency
direction; see ADR-0002 for the staged migration and the full current→target map. Hard rule after
migration: `axion-core` has **no** UI, network, or storage dependency, and CI fails if
`cargo tree -p axion-core` contains `slint`, `redb`, or an adapter crate.

| Layer | Crates (target) |
| --- | --- |
| Domain | `axion-core` |
| Application | `axion-agent`, `axion-tools`, `axion-automation`, `axion-skills` |
| Adapters | `axion-store`, `axion-providers`, `axion-auth`, `axion-shim`, `axion-adapters`, `axion-mcp`, `axion-acp`, `axion-sandbox`, `axion-browser`, `axion-android`, `axion-ios`, `axion-docs`, `axion-code`, `axion-voice`, `axion-update`, `axion-telemetry` |
| Shared surface | `axion-surface` |
| UI | `axion-ui` (Slint only) |
| Composition | `axion-app` (binary) |

## 3. Ports and adapters

Every port has a preferred and a boring fallback (Constitution II.6).

| Port | Preferred | Fallback | Owner |
| --- | --- | --- | --- |
| Model provider | HTTP adapter per protocol | deterministic mock / local Ollama | `axion-providers` |
| Credential | OS keychain + refresh | manual capture (session memory) | `axion-auth` |
| Store | redb event log + views | JSON export/import | `axion-store` |
| Search | tantivy index | linear scan | `axion-store` |
| Remote surface | CDP / emulator gRPC / simctl | screenshot polling + command input | `axion-surface` |
| Sandbox | Landlock+seccomp / Seatbelt / AppContainer | plain process + explicit warning | `axion-sandbox` |
| Documents | native Rust engine | bundled CLI (LibreOffice/Pandoc) with ADR | `axion-docs` |
| Speech | local STT | cloud STT with consent / text input | `axion-voice` |
| Update | signed updater + rollback | manual download | `axion-update` |
| Telemetry | off | local-only log | `axion-telemetry` |

## 4. Threading and rendering

- Slint runs on the main thread. A multi-threaded tokio runtime runs off-thread.
- Cross-thread UI updates use weak window handles and `slint::invoke_from_event_loop`.
- The UI thread never blocks; long work runs in adapters and reports through channels.
- List models update in batches no faster than 60 Hz. Streamed frames use shared pixel buffers; if
  copies are too slow in S-03, evaluate GPU texture sharing.
- Cancellation is cooperative plus process-tree termination (kill switch ≤ 1 s).

## 5. Storage

- One writer actor, concurrent readers; redb per profile; versioned schema with backup before
  migration; blobs content-addressed on disk and indexed in redb.
- Sessions are an append-only event log; UI views are materialized projections.
- Tables: `meta`, `profiles`, `workspaces`, `sessions`, `events`, `message_views`,
  `artifact_index`, `providers`, `accounts` (no secrets), `auth_level_health`, `probe_log`,
  `adapter_defs`, `shim_rules`, `turn_queue`, `model_cache`, `skills`, `automations`, `runs`,
  `audit_log`, `search_index`.
- Big-endian composite keys for ordered range scans; values carry a schema-version tag.

## 6. Connectivity and auth

- Ladder resolution is a single interface returning a credential for a target level; levels can be
  demoted, reordered, and patched by a signed capability file with offline fallback.
- Tokens live only in the keychain; credential reuse is read-only and never writes back.
- Multi-account rotation is per provider, with per-session pinning and a visible serving account.
- The shim binds loopback with a per-run bearer and data-driven rules.

## 7. Security boundaries

Untrusted data: model output, tool output, web pages, emulator text, documents, MCP results. It
never gains user authority. Permissions are evaluated before any effect; destructive or exfiltrating
actions after untrusted content require fresh approval. Shell and file tools run in the OS sandbox
where available; weaker guarantees are stated plainly. The audit log is append-only; the kill
switch stops all work within one second.

## 8. Performance budgets (validated in the plan)

| Budget | Target |
| --- | --- |
| Cold start to interactive shell | < 1.5 s |
| Idle memory, no runtime | < 250 MB |
| 10,000-message scroll | Smooth on reference hardware |
| Streamed frames | ≥ 24 fps at 720p |
| Input latency (browser/device dock) | < 100 ms |
| Search at 100k messages | < 200 ms |
| Theme switch | < 100 ms |
| Ladder fallback decision | < 2 s |
| Kill switch | ≤ 1 s |

Reference hardware is open decision #7; budgets are not meaningful until it is fixed.

## 9. Known baseline debts

From [R00](../research/findings/R00-baseline-audit.md):

1. `axion-core` depends on all adapters (layer inversion).
2. The transcript is not virtualized (`ui/WorkbenchView.slint` iterates all entries).
3. No `rust-toolchain.toml`, CI, `deny.toml`, `clippy.toml`, or `rustfmt.toml`.
4. The test suite has not been executed in this session; no green claim.
5. Nine themes and 11 locales already exist and must be kept discoverable.

## 10. Constitution check (draft)

| Article | Status | Note |
| --- | --- | --- |
| I Product | pending | Event-sourced reversibility and transparency must be demonstrated in M2 |
| II Architecture | **fails today** | Core→adapter inversion; ADR-0002 fixes it before M2 |
| III Security | pending | Permission engine + sandbox at M2/M4 |
| IV Connectivity | pending | Ladder + capability file at M3 |
| V Quality | pending | CI and test baseline at M0 |
| VI Supply chain | partial | License ADR accepted; deny/audit/SBOM at M0/M11 |
| VII UX | pending | Wireframes and disabled-reason audit at G1/M0 |
| VIII Governance | pass | Specs, plans, tasks, and code move together |

## 11. ADRs

- Accepted (ratified at G0): [ADR-0001 license](../decisions/ADR-0001-license.md).
- Proposed: [ADR-0002 crate layout](../decisions/ADR-0002-crate-layout.md).
- Backlog 0003–0025: see [decisions/README.md](../decisions/README.md); each is decided at G3 or
  earlier as listed in the [research plan](../research/research-plan.md) §5.
