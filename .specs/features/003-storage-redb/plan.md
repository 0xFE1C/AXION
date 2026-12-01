# Plan - Feature 003 - Storage (redb)

Status: **Not authored** (Phase 3; G3 approval required). This file states HOW once research and spikes close.
Milestone: M0 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md)

## 1. Summary and approach

Pending G3. Approach must satisfy every AC and the blocked paths in spec §8.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | pending | To be justified at G3 |
| II Architecture | pending | To be justified at G3 |
| III Security | pending | To be justified at G3 |
| IV Connectivity | pending | To be justified at G3 |
| V Quality | pending | To be justified at G3 |
| VI Supply chain | pending | To be justified at G3 |
| VII UX | pending | To be justified at G3 |
| VIII Governance | pending | To be justified at G3 |

## 3. Architecture and components

Pending G3. Expected contracts:

- StorePort: append event, read views, search, export/import, backup/restore.
- Event schema with schema-version tag.
- Artifact content-addressed store.

## 4. Data model and storage

Tables from seed §5.4: meta, profiles, workspaces, sessions, events, message_views, artifact_index, providers, accounts, auth_level_health, probe_log, adapter_defs, shim_rules, turn_queue, model_cache, skills, automations, runs, audit_log, search_index.

See [data-model.md](data-model.md) for the draft entity list.

## 5. Contracts

See [contracts/README.md](contracts/README.md). Traits, events, schemas, and protocol versions are fixed at G3.

## 6. Key decisions (ADR links)

- [ADR-0001 license](../../decisions/ADR-0001-license.md) (accepted provisional).
- [ADR-0002 crate layout](../../decisions/ADR-0002-crate-layout.md) (proposed).
- Feature-specific ADRs are listed in the research plan and created at G3.

## 7. Test strategy

Unit, contract, integration, end-to-end, UI snapshot, performance, and accessibility layers per [test-strategy.md](../../quality/test-strategy.md). Every AC has a named test.

## 8. Fallback implementations and degradation behavior

Every port has a preferred and a boring fallback. The per-requirement fallback table is spec §8; implementation detail lands here at G3.

## 9. Security and threat notes

Threat-model review is required before G3 approval. Untrusted content never gains user authority; secrets stay in the keychain.

## 10. Rollout, migration, rollback

Feature flag or gated milestone; no silent data migration. Storage migrations require a backup (REQ-003-01).

## 11. Risks and mitigations

See the research plan risk table and the baseline audit. Add feature-specific risks at G3.

## 12. Research references

- [Research plan](../../research/research-plan.md) · [Provider map](../../research/provider-compliance.md)
- Prior inputs: [docs/research](../../../docs/research/) (Indonesian, 2026-11-30).
