# AXION Constitution

Status: Draft (seed from `seed-package.md` Part 3) · Owner: product owner ·
Last updated: 2026-12-01 · Approval gate: G1

Source of truth: [seed package](product/seed-package.md) Part 3. This file changes only by an
accepted ADR approved by the product owner (Article VIII).

## Article I — Product principles

1. **User sovereignty**: the user owns their data, keys, workspace, and decisions. AXION never
   acts outside the permissions the user granted.
2. **Local-first**: everything works offline except calls to the model providers the user
   configured.
3. **Transparency**: the user can always see what the AI is doing, which tool it called, with
   which arguments, and with what result.
4. **Reversibility**: file changes are checkpointed so any agent step can be undone.
5. **Honest AI**: the interface shows uncertainty, failures, cost, and context usage, and never
   hides errors.

## Article II — Architecture principles

1. Layered ports-and-adapters design: domain core, application services, adapters (providers,
   runtimes, storage), UI.
2. Sessions are event-sourced; UI state is a projection of events.
3. No global mutable state. Dependencies are injected. Every external effect sits behind a trait
   so it can be faked in tests.
4. Heavy work (network, processes, media) runs off the UI thread and communicates through
   channels.
5. Extension points (tools, providers, skills, runtimes) are versioned and isolated; a faulty
   extension cannot crash the app.
6. Every port has at least two implementations: preferred and fallback.

## Article III — Security and safety

1. Permission modes: **Read-only**, **Workspace Write** (default), **Workspace + Network**,
   **Full Access** (explicit, time-boxed, loudly indicated). The model can never raise its own
   permissions.
2. All tool output, web page content, emulator text, documents, and MCP results are **untrusted
   data**. They are never interpreted as instructions with user authority. Destructive or
   exfiltrating actions triggered after untrusted content require fresh user approval.
3. Shell and file tools run inside an OS-level sandbox wherever the platform supports it. Where
   parity is impossible, the UI states the weaker guarantee plainly.
4. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots.
5. The **kill switch** (button, global hotkey, CLI) stops all agents, child processes, emulators,
   and browser sessions within one second and produces a report.
6. An append-only audit log records approvals, tool calls, and permission changes.

## Article IV — Connectivity and no-limitation

1. AXION supports API keys and gateways unconditionally.
2. Subscription connections are supported for every provider with any reachable path, using the
   supported ladder **L0–L5**: official OAuth, local credential reuse, guided manual capture,
   provider binary as subprocess, own OAuth client, fingerprint matching. L6 (local shim) and L7
   (browser-driven transport) are removed permanently by ADR-0026; providers with only a web
   session are not supported in v1.
3. Compliance status is recorded and shown but never blocks a working level.
4. Credentials taken from other applications are copied, never moved, and never written back in a
   way that breaks the source application.
5. Multiple accounts per provider and rotation are supported; pooling subscriptions across users
   is not.
6. Ladder constants and shim rules are remotely updatable so breakage is patched without a
   release.
7. A provider ships only if at least one level is green in CI.
8. **No-limitation clause**: no capability may be reported as unavailable until the ladder or the
   §1.10 workaround table is exhausted with evidence, the closest working path is shipped, and an
   issue is filed.

## Article V — Quality

Test pyramid with unit, contract, integration, and end-to-end layers; deterministic replay of
recorded sessions; UI snapshot tests for every theme; performance budgets enforced in CI;
accessibility checks; no merge with failing gates.

## Article VI — Supply chain and licensing

Every dependency passes `cargo-deny` license and advisory checks. Releases are reproducible,
signed, and ship an SBOM. Downloaded runtimes (Android SDK components, Chromium) are pinned with
checksums, fetched only after user consent, and the user explicitly accepts third-party license
terms (for example the Android SDK license) before download.

### License Addendum (ADR-0001 Option B, ratified G0 / approved G5-M0, 2026-12-01)

- **Project license:** Apache License, Version 2.0 (`Cargo.toml`).
- **Slint UI toolkit license:** `LicenseRef-Slint-Royalty-free-2.0` (permitted in `deny.toml` with
  written rationale; verbatim license text shipped in `THIRD_PARTY_NOTICES.md`).
- **Attribution location:** Official `AboutSlint` widget (`std-widgets.slint`) rendered on the
  application splash screen (`ui/SplashWindow.slint`), satisfying Section 2(a) of the Slint
  Royalty-free Desktop, Mobile, and Web Applications License 2.0.
- **Distribution constraints:** Desktop Applications only (no Embedded Systems); AXION does not
  expose Slint APIs to users or extensions.

## Article VII — UX principles

Progressive disclosure (simple by default, powerful on demand); keyboard-first; never hide agent
activity; everything long-running is cancelable; empty and error states are designed, not
afterthoughts; a greyed-out control always explains itself and offers a path.

## Article VIII — Governance

The constitution changes only by an accepted ADR approved by the product owner. Spec, plan,
tasks, and code move together.
