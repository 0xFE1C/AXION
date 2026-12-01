# Data Model - Feature 005 - Account connections and subscription modes

Status: Draft (Phase 3). Entity names are indicative until the plan fixes them.

accounts (no secrets), auth_level_health, probe_log, capability_file cache, account_pin per session, disclosure acknowledgements (audit log).

## Entities

To be enumerated at G3, aligned with the redb tables in [seed §5.4](../../product/seed-package.md).

## Keys and indexes

To be decided in ADR-0005 (storage) and the feature plan.

## Migrations and retention

Every migration is preceded by a backup (REQ-003-01). Retention and export rules are defined per entity.

## Privacy

No secrets in any table (Constitution Art. III.4). Personal data is exportable and deletable.
