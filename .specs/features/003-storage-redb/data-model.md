# Data Model - Feature 003 - Storage (redb)

Status: Draft (Phase 3). Entity names are indicative until the plan fixes them.

Tables from seed §5.4: meta, profiles, workspaces, sessions, events, message_views, artifact_index, providers, accounts, auth_level_health, probe_log, adapter_defs, shim_rules, turn_queue, model_cache, skills, automations, runs, audit_log, search_index.

## Entities

To be enumerated at G3, aligned with the redb tables in [seed §5.4](../../product/seed-package.md).

## Keys and indexes

To be decided in ADR-0005 (storage) and the feature plan.

## Migrations and retention

Every migration is preceded by a backup (REQ-003-01). Retention and export rules are defined per entity.

## Privacy

No secrets in any table (Constitution Art. III.4). Personal data is exportable and deletable.
