# Risk Register

Status: Living register · Review at M0, M3, M4, and M11 · Owner: engineering/product owner

| ID | Risk | Likelihood | Impact | Trigger | Mitigation | Owner | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| RISK-001 | License incompatibility | Low | High | A release artifact or dependency audit | ADR-0001 option B; AboutSlint; deny allowlist | product owner | Mitigated at G0 |
| RISK-002 | Baseline tests fail or hang | High | High | M0-04 | Record per-crate; fix or file issues; no green claim before | engineering | Open |
| RISK-003 | Spikes unexecuted | High | High | M0/M3 reviews | S-01/S-07/S-08 first; briefs ready | engineering | Open |
| RISK-004 | No live provider verification | High | High | Before M3 release gate | S-09 with test accounts; playbooks documented-only | research | Open |
| RISK-005 | Android CLI deprecation | High | Medium | M6 provisioning | Adapter; switch to `android sdk`/`android emulator` | engineering | Open |
| RISK-006 | PPTX writer absent | Medium | Medium | M9 | Template-clone + render gate; bundled tool ADR | engineering | Open |
| RISK-007 | Apple legal/private API limits | Medium | High | M7 | simctl/ACP; remote Mac; no redistribution | engineering | Open |
| RISK-008 | redb 2→5 upgrade breaks keys | Medium | High | Storage migration | Backup; fixtures; `Database::upgrade()` | engineering | Open |
| RISK-009 | macOS sandbox weaker than claimed | Medium | High | M4 | Capability tiers; plain UI text | security | Open |
| RISK-010 | CPG incorrect call edges | Medium | Medium | M10 | R12 fixes; `calls_unresolved`; fixtures | engineering | Open |
| RISK-011 | Umbrella tasks hide scope | High | Medium | Every milestone | Split into PR-sized tasks; evidence ledger | engineering | Open |
| RISK-012 | Legacy docs links broken | High | Low | Docs review | M0-11 cleanup | engineering | Open |
| RISK-013 | 8 baseline defects | High | High | M0/M2/M3 | R00 §8; fix under owning features | engineering | Open |
| RISK-014 | 11-locale QA burden | Medium | Medium | Every UI change | Locale QA matrix; string CI | product owner | Open |
| RISK-015 | Reference hardware mismatch | Medium | Medium | Performance gate | A-037 baseline (8-core/16GB/1080p) | product owner | Open |
| RISK-016 | Provider ToS/account restriction | Medium | High | Any non-official level | Disclosure; quota-only rotation; API paths | product owner | Open |
| RISK-017 | Cookie/web reintroduction | Low | High | A PR touching L6/L7 | ADR-0026; validator/doc checks; new ADR required | engineering | Controlled |

## Rules

- A risk with `Impact: High` and `Likelihood: High` is a milestone blocker until mitigated.
- New risks get an ID and a linked finding, ADR, or issue.
- The G5/G6 reports copy the open high risks verbatim; no silent removal.