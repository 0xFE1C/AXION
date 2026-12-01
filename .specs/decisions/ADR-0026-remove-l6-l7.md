# ADR-0026 — Removal of L6/L7 and Cookie-Web Transport

Status: **Accepted (owner decision, 2026-12-01)** · Date: 2026-12-01 · Deciders: product owner, engineering

## Context and decision drivers

CR-002/A-049 excluded cookie, localStorage-token, and storageState capture from supported
connections. L6 (local shim over a web surface) and L7 (browser-driven transport) exist only to
reuse a web session; with cookie capture excluded they have no supported path. Keeping them as
"dormant" options would keep a large attack surface, ambiguous ToS risk, and a misleading ladder.

## Options considered

- **A: keep L6/L7 dormant for a future release.** Rejected: dead code, unclear policy, and users
  would still be told they exist.
- **B: remove L6/L7 permanently; ladder is L0-L5.** Adopted.
- **C: keep L7 as an in-app browser login without cookie export.** Rejected: it still depends on a
  web session and cookie internals; the owner chose a clean API/OAuth/device/CLI surface.

## Decision

- The supported ladder is **L0-L5**: official OAuth, read-only local credential reuse, manual
  capture (API key or setup-token), provider binary/CLI/ACP, own OAuth client, and versioned
  fingerprint matching.
- **L6 (shim) and L7 (browser transport) are removed permanently** from the architecture and the
  backlog. Feature 021 (connectivity shim) is a tombstone; it has no active requirements or tasks.
- The capability file no longer carries shim rules; the `shim_rules` table and the shim contract are
  removed from the active data model/contracts.
- Providers that expose **only** a web session are not supported in v1. The Connection Center must
  say so plainly and show the nearest API/OAuth/CLI path; reintroducing a web path requires a new
  ADR accepted by the owner.

## Fallback if the decision fails

If a release-blocking provider turns out to have no API/OAuth/CLI path, the owner may accept a new
ADR that reintroduces a narrowly scoped transport with a fresh threat model. Until then the provider
is not on the release-blocking list.

## Consequences

- Positive: smaller attack surface, no cookie/ToS ambiguity, clearer user promises.
- Negative: some consumer-only providers cannot be connected; users of those providers lose access.
- Follow-ups: remove shim references from data model, contracts, tests, and threat model; keep the
  research findings as historical references only.

## References

- CR-002; A-049; R03a/R03b; ADR-0007 (amended); ADR-0023 (superseded).
