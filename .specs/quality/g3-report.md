# Gate G3 Report — Plan

Date: 2026-12-01 · Status: **Approved** — owner decisions recorded 2026-12-01; spike execution deferred
Template: seed §8.5 · Phase: 3 Plan

## 1. What was completed

- [Architecture](../plan/architecture.md): ports/adapters, crate target and migration, threading, storage,
  auth resolver, performance budgets, known debts.
- [Data model](../plan/data-model.md): tables, keys, event envelope, blobs, search, migrations, retention.
- [Contracts](../plan/contracts.md): ports, canonical types, ladder types, capability file, shim/adapter
  schemas, error codes, versioning.
- **ADRs 0003–0025**: 23 new ADRs in [decisions/](../decisions/README.md). Accepted at G0/G2: 0007 (ladder),
  0013 (iOS), 0016 (CPG), 0018 (i18n), 0019 (skills), 0022 (rotation). Proposed for G3: the rest.
- [Test strategy](test-strategy.md): layers, fixtures, CI gates, budgets, current gaps.
- [Threat model](threat-model.md): assets, boundaries, threats, mitigations, platform residuals.
- [Spike briefs S-01…S-12](../plan/spikes/README.md): objective, method, acceptance, evidence for each.
- [Traceability](traceability.md): 97 REQ → 133 AC → 115 tasks view from `backlog.json`.
- G1 and G2 approved on 2026-12-01; specs 001–023 are `spec-approved`.

## 2. Evidence

| Claim | Evidence |
| --- | --- |
| SDD consistency | `python3 scripts/validate_specs.py` → OK (23 features, 97 REQ, 133 AC, 115 tasks) |
| ADR completeness | 25 ADR files (0001–0025) in `decisions/` |
| Spike planning | 12 briefs in `plan/spikes/` |
| Traceability | 97 requirement rows in `quality/traceability.md` |
| No builds/tests | Owner instruction A-023; no green claim is made |

## 3. Decisions

- **Accepted:** ADR-0001 (license, G0), ADR-0007 (ladder, G0/G2), ADR-0013 (iOS, G2),
  ADR-0016 (CPG, G2), ADR-0018 (i18n, G2), ADR-0019 (skills, G2), ADR-0022 (rotation, G2).
- **Proposed for G3:** ADR-0002 (crate layout), 0003 (threading), 0004 (event sourcing), 0005 (redb),
  0006 (canonical model), 0008 (MCP/ACP), 0009 (sandbox), 0010 (browser), 0011 (surface), 0012
  (Android), 0014 (documents), 0015 (LaTeX/Typst), 0017 (updates), 0020 (secrets vault), 0021
  (capability file), 0023 (shim), 0024 (custom adapters), 0025 (turn queue).

## 4. Risks and unknowns

| Risk | Impact | Owner | Mitigation |
| --- | --- | --- | --- |
| Spikes not executed | Performance/feasibility unproven | engineering | Briefs ready; run at M0/M3/M5/M6/M7 |
| Reference hardware unknown | Budgets unverifiable | product owner | Open decision #7 |
| No provider credentials | No green level yet | research | S-09 with test accounts |
| No Apple hardware in CI | iOS path unproven | engineering | S-05 remote Mac |
| PPTX writer risk | Feature 016 partial | engineering | Template path + ADR-0014 |
| Android CLI deprecation | Provisioning risk | engineering | Adapter + early switch |
| redb 2→5 upgrade | Key-encoding risk | engineering | Backup + fixtures |
| macOS sandbox guarantee | Weaker confinement | security | State the tier plainly |

## 5. Blocked

```
Blocked: executing spikes S-01..S-12 during SDD authoring
Tried: official docs, local code audit, frame-size estimates, protocol fixtures plan
Result: owner instruction A-023 forbids builds/tests during SDD authoring; no Mac/hardware for some spikes
Ships instead: complete spike briefs with method, acceptance, and evidence; execution at the owning milestone
User loses: no performance or sandbox guarantee at G3 (not promised)
Issue: S-01..S-12, owners by milestone
```

```
Blocked: reference-hardware budget validation
Tried: seed budgets, local machine inspection, upstream design goals
Result: no owner-approved hardware baseline
Ships instead: budgets marked provisional; spike measurements will set them
User loses: no enforceable perf budget until G3 follow-up
Issue: open decision #7
```

## 6. Owner decisions recorded at G3 (2026-12-01)

| # | Decision | Answer |
| --- | --- | --- |
| 1 | ADR bundle | All proposed ADRs accepted; ADR-0002–0006, 0008–0012, 0014–0015, 0017, 0020–0021, 0023–0025 are now Accepted (G3) |
| 2 | Browser engine (#6) | Managed Chromium/CDP primary; installed Chrome/Edge fallback |
| 3 | Reference hardware (#7) | 8-core CPU, 16 GB RAM, 1080p, integrated GPU |
| 4 | Distribution / CLI / probes (#14/#15/#16) | GitHub Releases signed, no app stores; provider CLIs as managed/bundled runtimes where the license permits (download-on-consent otherwise); health probes opt-in, 15-minute interval |

```
Blocked: redistributing a provider CLI binary whose license does not permit it
Tried: license review of Codex/Claude Code/Gemini CLI/Antigravity packages
Result: redistribution terms are not uniformly permissive
Ships instead: managed runtime downloaded with consent, pinned/checksummed; bundled only where permitted; detect-only fallback
User loses: a single offline installer containing every CLI
Issue: follow-up per provider before M3 packaging
```

## 7. Proposed next phase

G4 — validate `backlog.json` (tasks, gates, priorities, dependencies, verify commands) and produce the
milestone-to-task mapping. Then M0 starts with the test baseline, CI, toolchain pin, and the first
spikes. No production feature code before G3 approval.

**Gate status: Approved for G3.** Implementation may start at M0 after G4 task approval.
