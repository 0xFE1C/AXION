# Data Model - Feature 001 - App shell and design system

Status: Draft (Phase 3). Entity names are indicative until the plan fixes them.

No product data table. Theme tokens are code; the persisted appearance preference lives in onboarding/settings state.

## Entities

To be enumerated at G3, aligned with the redb tables in [seed §5.4](../../product/seed-package.md).

## Keys and indexes

To be decided in ADR-0005 (storage) and the feature plan.

## Migrations and retention

Every migration is preceded by a backup (REQ-003-01). Retention and export rules are defined per entity.

## Privacy

No secrets in any table (Constitution Art. III.4). Personal data is exportable and deletable.
