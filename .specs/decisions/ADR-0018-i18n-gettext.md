# ADR-0018 — Internationalization

Status: **Accepted (G2 owner decision)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

The UI already ships 11 locales; G2 made all of them first-class at launch; Slint uses gettext catalogs.

## Options considered

- A: runtime-downloaded translations (rejected: offline-first, supply chain).
- B: bundled gettext catalogs for 11 locales with QA gates (adopted).
- C: English-only (rejected by G2).

## Decision

Adopt B. English is the source language; every user-facing string uses @tr; catalogs are bundled per locale (ar, de, es, fr, id, ja, ko, pt-BR, ru, zh-CN, zh-TW). Layout and string QA cover every locale; RTL support is verified for ar. Missing keys fall back to English and are reported in CI. No runtime translation downloads.

## Fallback if the decision fails

If a catalog is incomplete, ship the English string and list the missing key; never block the UI.

## Consequences

Positive: consistent offline i18n. Negative: QA across 11 locales for every UI change. Follow-ups: locale QA matrix at M0/G1.

## References

- R05 (i18n)
- G2 A-029, A-006

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
