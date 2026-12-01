# Plan - Feature 024 - Provider Connection Playbooks

Status: **Draft (CR-001)**. Plan becomes normative at the delta G3 review.
Milestone: M3 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md)

## 1. Summary and approach
One static playbook per provider under `.specs/plan/providers/`, validated by a doc test and consumed by
the Connection Center through a playbook registry. Runtime constants (endpoints, headers, selectors)
are delivered by the signed capability file; the playbook is the human/agent readable runbook.

## 2. Constitution check
| Article | Pass | Notes |
| --- | --- | --- |
| I Product | pending | User-controlled connection |
| II Architecture | pending | Playbook registry behind a port |
| III Security | pending | No secrets in playbooks; disclosure |
| IV Connectivity | pass | Ladder and equal levels |
| V Quality | pending | Doc test + fixtures |
| VI Supply chain | pending | Sources and licenses |
| VII UX | pending | Connection Center render |
| VIII Governance | pass | CR-001 recorded |

## 3. Architecture and components
- `PlaybookRegistry`: loads provider playbooks and exposes status/last-verified.
- `ConnectionCenterView`: renders the matrix, instructions card, try-next, wire-it-yourself.
- `VerificationRunner`: runs a level's verification step with a timeout.
- `CapabilityFile`: carries runtime constants; playbooks reference them.

## 4. Data model and storage
See [data-model.md](data-model.md). No secrets; metadata only.

## 5. Contracts
See [contracts/README.md](contracts/README.md). Playbook schema, registry, verification result.

## 6. Key decisions
ADR-0007 (ladder), ADR-0021 (capability file), ADR-0023 (shim), ADR-0024 (custom adapters).

## 7. Test strategy
Doc test for required sections, secret scan, contract fixtures for Moonshot/GLM, UI test for the
Connection Center, freshness check in the release checklist.

## 8. Fallback implementations and degradation behavior
Per spec section 8; unknown steps are explicit; API-only or web-only paths remain.

## 9. Security and threat notes
Untrusted provider content; keychain-only secrets; disclosure before non-official levels.

## 10. Rollout, migration, rollback
Static playbooks ship with the app; capability-file updates can change constants without a release.

## 11. Risks and mitigations
Vendor UI/API changes; region differences; ToS; stale docs. Re-verify within 30 days; capability file.

## 12. Research references
R03, R03a (Kimi/Z.ai), provider-compliance, official provider docs.
