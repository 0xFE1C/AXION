# Tasks - Feature 024 - Provider Connection Playbooks

Status: **Approved (CR-001, 2026-12-01)** — implementation at M3.
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests
- [ ] TASK-024-01 [P] Write the doc test for required playbook sections and the secret scan  (AC-024-01, AC-024-04)
  - blocked by: none · verify: `python3 scripts/validate_specs.py` · status: pending

## Phase B - Preferred implementation
- [ ] TASK-024-02 [P] Author playbooks for all supported providers, including Kimi and Z.ai  (REQ-024-01, REQ-024-02, REQ-024-03, REQ-024-06, AC-024-06)
  - blocked by: TASK-024-01 · verify: doc test · status: pending
- [ ] TASK-024-03 [P] Record Moonshot and GLM API fixtures and verification steps  (REQ-024-03, AC-024-03)
  - blocked by: TASK-024-02 · verify: fixture replay · status: pending

## Phase C - Fallback and degradation
- [ ] TASK-024-04 Verify cookie capture and L6/L7 are excluded; implement API/device-flow paths  (REQ-024-03, REQ-024-04, REQ-024-07, AC-024-07)
  - blocked by: TASK-024-02 · verify: shim/browser rule tests · status: pending

## Phase D - Integration and UI
- [ ] TASK-024-05 Render playbooks in the Connection Center  (REQ-024-05, AC-024-05, AC-024-06)
  - blocked by: TASK-024-02 · verify: UI test · status: pending

## Phase E - Hardening, docs, evidence
- [ ] TASK-024-06 Freshness check and release-list alignment  (AC-024-05)
  - blocked by: TASK-024-05 · verify: release checklist · status: pending
