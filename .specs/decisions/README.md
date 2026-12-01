# Decisions (ADR Index)

Rules: one ADR per decision, template from seed §8.4. An ADR is `Proposed` until the owner or
delegated decider accepts it in writing. The constitution changes only through an accepted ADR
(Article VIII). ADR IDs are stable; superseding ADRs reference the old one.

| ADR | Topic | Status | Gate |
| --- | --- | --- | --- |
| [0001](ADR-0001-license.md) | Project license and Slint license option | **Accepted provisional** (owner 2026-12-01) | G0 |
| [0002](ADR-0002-crate-layout.md) | Crate layout and dependency rules | Proposed | G3 |
| 0003 | Async runtime and Slint threading model | Backlog | G3 |
| 0004 | Event-sourced session model | Backlog | G3 |
| 0005 | redb schema and search index | Backlog | G3 |
| 0006 | Canonical message model and provider abstraction | Backlog | G3 |
| 0007 | Subscription ladder, credential reuse, fingerprint registry | Backlog | G3 |
| 0008 | Tool schema, MCP, and ACP strategy | Backlog | G3 |
| 0009 | Sandbox strategy per OS | Backlog | G3 |
| 0010 | Embedded browser approach (S-02) | Backlog | G3 |
| 0011 | Remote surface abstraction and frame transport (S-03) | Backlog | G3 |
| 0012 | Android control path (S-04) | Backlog | G3 |
| 0013 | iOS control path and remote-Mac transport (S-05) | Backlog | G3 |
| 0014 | Document engines | Backlog | G3 |
| 0015 | LaTeX strategy and Typst fallback | Backlog | G3 |
| 0016 | Code intelligence stack | Backlog | G3 |
| 0017 | Update channel and signing | Backlog | G3 |
| 0018 | Internationalization | Backlog | G3 |
| 0019 | Skills trust model | Backlog | G3 |
| 0020 | Secrets vault for test credentials | Backlog | G3 |
| 0021 | Capability-file format, signing, rollout, offline fallback | Backlog | G3 |
| 0022 | Multi-account rotation and quota policy | Backlog | G3 |
| 0023 | Shim architecture, rule format, threat model | Backlog | G3 |
| 0024 | Custom adapter format and template engine | Backlog | G3 |
| 0025 | Turn queue and degradation policy | Backlog | G3 |

## When an ADR is required

- Any new crate or third-party dependency beyond the approved set.
- Any change to the constitution, license, supported platforms, or security guarantee.
- Any decision with two credible alternatives and a hard-to-reverse consequence.
- Any deviation from a port/fallback rule or a gate rule.

## ADR checklist

- Context and decision drivers
- Options with evidence (`repo@commit`, URL + access date, or spike result)
- Decision
- Fallback if the decision fails
- Consequences (positive, negative, follow-ups)
