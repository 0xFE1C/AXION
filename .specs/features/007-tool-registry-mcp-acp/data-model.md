# Data Model - Feature 007 - Tool registry, MCP, and ACP

Status: Draft (Phase 3). Entity names are indicative until the plan fixes them.

Tool definition, server config (no secrets), enablement overrides, invocation records.

## Entities

To be enumerated at G3, aligned with the redb tables in [seed §5.4](../../product/seed-package.md).

## Keys and indexes

To be decided in ADR-0005 (storage) and the feature plan.

## Migrations and retention

Every migration is preceded by a backup (REQ-003-01). Retention and export rules are defined per entity.

## Privacy

No secrets in any table (Constitution Art. III.4). Personal data is exportable and deletable.
