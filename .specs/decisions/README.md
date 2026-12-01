# Decisions (ADR Index)

Rules: one ADR per decision, template from seed §8.4. An ADR is `Proposed` until the owner or
delegated decider accepts it in writing. The constitution changes only through an accepted ADR
(Article VIII). ADR IDs are stable; superseding ADRs reference the old one.

| ADR | Topic | Status | Gate |
| --- | --- | --- | --- |
| [0001](ADR-0001-license.md) | Project License and Slint License Option | Accepted (ratified at G0, 2026-12-01) | G0/G2 |
| [0002](ADR-0002-crate-layout.md) | Workspace Crate Layout and Dependency Rules | Accepted (G3, 2026-12-01) | G3 |
| [0003](ADR-0003-async-runtime-slint-threading.md) | Async Runtime and Slint Threading Model | Accepted (G3, 2026-12-01) | G3 |
| [0004](ADR-0004-event-sourced-sessions.md) | Event-Sourced Session Model | Accepted (G3, 2026-12-01) | G3 |
| [0005](ADR-0005-redb-schema-search.md) | redb Schema and Search Index | Accepted (G3, 2026-12-01) | G3 |
| [0006](ADR-0006-canonical-message-model.md) | Canonical Message Model and Provider Abstraction | Accepted (G3, 2026-12-01) | G3 |
| [0007](ADR-0007-subscription-ladder-fingerprints.md) | Subscription Ladder, Credential Reuse, and Fingerprint Registry | Accepted (G0/G2; amended by ADR-0026: L6/L7 removed) | G0/G2 |
| [0008](ADR-0008-tool-mcp-acp.md) | Tool Schema, MCP, and ACP Strategy | Accepted (G3, 2026-12-01) | G3 |
| [0009](ADR-0009-sandbox-per-os.md) | Sandbox Strategy per OS | Accepted (G3, 2026-12-01) | G3 |
| [0010](ADR-0010-embedded-browser-cdp.md) | Embedded Browser Approach | Accepted (G3, 2026-12-01) | G3 |
| [0011](ADR-0011-remote-surface-frame-transport.md) | Remote Surface Abstraction and Frame Transport | Accepted (G3, 2026-12-01) | G3 |
| [0012](ADR-0012-android-control-path.md) | Android Control Path | Accepted (G3, 2026-12-01) | G3 |
| [0013](ADR-0013-ios-control-path.md) | iOS Control Path and Remote-Mac Transport | Accepted (G2 owner decision) | G0/G2 |
| [0014](ADR-0014-document-engines.md) | Document Engines | Accepted (G3, 2026-12-01) | G3 |
| [0015](ADR-0015-latex-typst-strategy.md) | LaTeX Strategy and Typst Fallback | Accepted (G3, 2026-12-01) | G3 |
| [0016](ADR-0016-code-intelligence-cpg.md) | Code Intelligence Stack | Accepted (G2 owner decision) | G0/G2 |
| [0017](ADR-0017-update-signing.md) | Update Channel and Signing | Accepted (G3, 2026-12-01) | G3 |
| [0018](ADR-0018-i18n-gettext.md) | Internationalization | Accepted (G2 owner decision) | G0/G2 |
| [0019](ADR-0019-skills-trust.md) | Skills Trust Model | Accepted (G2 owner decision) | G0/G2 |
| [0020](ADR-0020-secrets-vault.md) | Secrets Vault for Test Credentials | Accepted (G3, 2026-12-01) | G3 |
| [0021](ADR-0021-capability-file.md) | Capability-File Format, Signing, Rollout, and Offline Fallback | Accepted (G3, 2026-12-01) | G3 |
| [0022](ADR-0022-multi-account-rotation.md) | Multi-Account Rotation and Quota Policy | Accepted (G2 owner decision) | G0/G2 |
| [0023](ADR-0023-shim-architecture.md) | Shim Architecture, Rule Format, and Threat Model | Superseded by ADR-0026 (removed permanently, 2026-12-01) | G3 |
| [0024](ADR-0024-custom-adapter-format.md) | Custom Adapter Format and Template Engine | Accepted (G3, 2026-12-01) | G3 |
| [0025](ADR-0025-turn-queue-degradation.md) | Turn Queue and Degradation Policy | Accepted (G3, 2026-12-01) | G3 |
| [0026](ADR-0026-remove-l6-l7.md) | Removal of L6/L7 and Cookie-Web Transport | Accepted (owner decision, 2026-12-01) | G3 |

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
