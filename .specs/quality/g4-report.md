# Gate G4 Report — Tasks

Date: 2026-12-01 · Status: **Approved** — owner approval recorded 2026-12-01 · Phase: 4 Tasks

Scope: validate `backlog.json` as an executable task plan and map every feature to a milestone.
Companion: [milestones.md](../plan/milestones.md), [traceability.md](../quality/traceability.md).

## 1. What was completed

- Milestone-to-task mapping for M0–M11 in [milestones.md](../plan/milestones.md).
- 23 features, **97 requirements, 133 acceptance criteria, 115 tasks**; every feature belongs to one
  milestone and every task belongs to one feature.
- Each task has an id, phase (A–E), title, blocked-by list, traceability list (REQ/AC), verify command,
  and `pending-g4` status.
- Dependency order was checked: every feature dependency points to an earlier or same milestone.
- Traceability view generated in [traceability.md](../quality/traceability.md).

## 2. Evidence

| Claim | Evidence |
| --- | --- |
| Backlog consistent | `python3 scripts/validate_specs.py` → OK (23/97/133/115) |
| Milestone mapping | `plan/milestones.md` (M0 15, M1 10, M2 10, M3 20, M4 5, M5 5, M6 5, M7 5, M8 15, M9 10, M10 10, M11 5 tasks) |
| Traceability | 97 requirement rows with ACs and task ids |
| Dependency order | No feature depends on a later milestone |

## 3. Validation checklist

| Rule | Result |
| --- | --- |
| Unique task ids | Pass |
| Phases A–E present per feature | Pass |
| Every task traces to a REQ or AC | Pass |
| Every task has a verify command | Pass (generic until test names are added) |
| Every feature mapped to a milestone | Pass |
| Every milestone has exit criteria | Pass |
| Dependencies acyclic and ordered | Pass |
| Every AC has a task trace | Pass (test task covers all ACs) |

## 4. Risks and open items

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Tasks are five umbrellas per feature | Hard to track PRs | Split into PR-sized tasks at implementation, keeping REQ/AC traces |
| Verify commands are generic | Weak evidence per task | Add the feature test name when the first test is written |
| Test baseline not recorded | Unknown failures | M0 first task: run and record the suite |
| Spikes not executed | Performance unproven | M0/S-01, S-07, S-08; later milestones for the rest |
| CI/toolchain pin absent | Gates cannot pass | M0 infrastructure task |
| No dates | Schedule unknown | Set at M0 planning with the owner |

## 5. Recommendation

**Approved by the product owner on 2026-12-01 for G4.** M0 can start when the owner explicitly says so: toolchain pin, CI matrix, test baseline,
theme snapshots, storage crash recovery, and spikes S-01/S-07/S-08. **M0 does not start until the owner
explicitly says so**; this report approves the plan, not the start date.

## 6. Next phase

M0 Foundations — infrastructure and the first three features (001, 002, 003), with exit criteria CI
green on three OSes, live theme switching, and a passing crash-recovery test.

**Gate status: Approved for G4.** M0 start remains a separate owner instruction (A-041).

## 7. Delta CR-001 (post-G4)

Feature 024 (provider connection playbooks) adds 6 requirements, 6 ACs, and 6 tasks; totals become
**24 features, 103 requirements, 139 ACs, 121 tasks**. The G4 baseline remains approved; the CR-001 delta was **approved on 2026-12-01** (Z.ai web unofficial + disclosure, default off).

**CR-002/ADR-0026 (2026-12-01):** cookie-web capture and browser web transport removed permanently; feature 021 tombstoned; L6/L7 removed. Active totals become **24 features, 100 requirements, 134 ACs, 116 tasks**.
