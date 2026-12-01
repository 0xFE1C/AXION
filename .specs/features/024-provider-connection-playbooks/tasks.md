# Tasks - Feature 024 - Provider Connection Playbooks

Status: **Complete (M3)** · Verified: 2026-12-01 (7/7 acceptance tests green via local loopback/fixtures and headless Connection Center UI render; live S-09 vendor checks remain gated on owner credentials)
Legend: [P] can run in parallel · (REQ-..., AC-...) traceability

## Phase A - Contracts and failing tests
- [x] TASK-024-01 [P] Write the doc test for required playbook sections and the secret scan  (AC-024-01, AC-024-04)
  - blocked by: none · verify: `cargo test -p axion-providers --test provider_playbooks_acceptance && python3 scripts/validate_specs.py` · status: done

## Phase B - Preferred implementation
- [x] TASK-024-02 [P] Author playbooks for all supported providers, including Kimi and Z.ai  (REQ-024-01, REQ-024-02, REQ-024-03, REQ-024-06, AC-024-06)
  - blocked by: TASK-024-01 · verify: `cargo test -p axion-providers --test provider_playbooks_acceptance` · status: done
- [x] TASK-024-03 [P] Record Moonshot and GLM API fixtures and verification steps  (REQ-024-03, AC-024-03)
  - blocked by: TASK-024-02 · verify: `cargo test -p axion-providers --test provider_playbooks_acceptance tst_024_03` · status: done

## Phase C - Fallback and degradation
- [x] TASK-024-04 Verify cookie capture and L6/L7 are removed; implement API/device-flow paths  (REQ-024-03, REQ-024-04, REQ-024-07, AC-024-07)
  - blocked by: TASK-024-02 · verify: `cargo test -p axion-providers --test provider_playbooks_acceptance tst_024_07` · status: done

## Phase D - Integration and UI
- [x] TASK-024-05 Render playbooks in the Connection Center  (REQ-024-05, AC-024-05, AC-024-06)
  - blocked by: TASK-024-02 · verify: `cargo test -p axion-app --test connection_center_ui tst_024_05` · status: done

## Phase E - Hardening, docs, evidence
- [x] TASK-024-06 Freshness check and release-list alignment  (AC-024-05)
  - blocked by: TASK-024-05 · verify: `cargo test -p axion-providers --test provider_playbooks_acceptance && cargo test -p axion-app --test connection_center_ui` · status: done
