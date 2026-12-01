# Test Plan

Generated from `backlog.json` on 2026-12-01. One planned test per acceptance criterion.

Total: **134 planned tests** across 23 active features.

| Tier | Count |
| --- | --- |
| contract | 39 |
| docs | 12 |
| e2e | 25 |
| integration | 36 |
| performance | 2 |
| security | 5 |
| ui | 15 |

| Test | AC | Tier | Planned path | Fixture | Command |
| --- | --- | --- | --- | --- | --- |
| TST-001-01 | AC-001-01 | ui | `tests/features/001-app-shell-design-system/TST-001-01.rs` | UI snapshot + keyboard traversal | `cargo test --workspace tst_001_01` |
| TST-001-02 | AC-001-02 | ui | `tests/features/001-app-shell-design-system/TST-001-02.rs` | UI snapshot + keyboard traversal | `cargo test --workspace tst_001_02` |
| TST-001-03 | AC-001-03 | ui | `tests/features/001-app-shell-design-system/TST-001-03.rs` | UI snapshot + keyboard traversal | `cargo test --workspace tst_001_03` |
| TST-001-04 | AC-001-04 | ui | `tests/features/001-app-shell-design-system/TST-001-04.rs` | UI snapshot + keyboard traversal | `cargo test --workspace tst_001_04` |
| TST-001-05 | AC-001-05 | ui | `tests/features/001-app-shell-design-system/TST-001-05.rs` | UI snapshot + keyboard traversal | `cargo test --workspace tst_001_05` |
| TST-001-06 | AC-001-06 | ui | `tests/features/001-app-shell-design-system/TST-001-06.rs` | automated contrast check | `cargo test --workspace tst_001_06` |
| TST-001-07 | AC-001-07 | integration | `tests/features/001-app-shell-design-system/TST-001-07.rs` | automated traversal test | `cargo test --workspace tst_001_07` |
| TST-001-08 | AC-001-08 | integration | `tests/features/001-app-shell-design-system/TST-001-08.rs` | disabled-control audit | `cargo test --workspace tst_001_08` |
| TST-002-01 | AC-002-01 | e2e | `tests/features/002-onboarding-settings/TST-002-01.rs` | onboarding end-to-end test | `cargo test --workspace tst_002_01` |
| TST-002-02 | AC-002-02 | e2e | `tests/features/002-onboarding-settings/TST-002-02.rs` | onboarding end-to-end test | `cargo test --workspace tst_002_02` |
| TST-002-03 | AC-002-03 | e2e | `tests/features/002-onboarding-settings/TST-002-03.rs` | onboarding end-to-end test | `cargo test --workspace tst_002_03` |
| TST-002-04 | AC-002-04 | e2e | `tests/features/002-onboarding-settings/TST-002-04.rs` | onboarding end-to-end test + locale QA matrix | `cargo test --workspace tst_002_04` |
| TST-002-05 | AC-002-05 | e2e | `tests/features/002-onboarding-settings/TST-002-05.rs` | onboarding end-to-end test | `cargo test --workspace tst_002_05` |
| TST-002-06 | AC-002-06 | e2e | `tests/features/002-onboarding-settings/TST-002-06.rs` | onboarding end-to-end | `cargo test --workspace tst_002_06` |
| TST-003-01 | AC-003-01 | contract | `tests/features/003-storage-redb/TST-003-01.rs` | storage contract + crash recovery | `cargo test --workspace tst_003_01` |
| TST-003-02 | AC-003-02 | contract | `tests/features/003-storage-redb/TST-003-02.rs` | storage contract + crash recovery | `cargo test --workspace tst_003_02` |
| TST-003-03 | AC-003-03 | contract | `tests/features/003-storage-redb/TST-003-03.rs` | storage contract + crash recovery | `cargo test --workspace tst_003_03` |
| TST-003-04 | AC-003-04 | contract | `tests/features/003-storage-redb/TST-003-04.rs` | storage contract + crash recovery | `cargo test --workspace tst_003_04` |
| TST-003-05 | AC-003-05 | contract | `tests/features/003-storage-redb/TST-003-05.rs` | storage contract + crash recovery | `cargo test --workspace tst_003_05` |
| TST-003-06 | AC-003-06 | security | `tests/features/003-storage-redb/TST-003-06.rs` | forced-kill recovery test | `cargo test --workspace tst_003_06` |
| TST-004-01 | AC-004-01 | contract | `tests/features/004-provider-gateway/TST-004-01.rs` | fixture contract tests + mock provider | `cargo test --workspace tst_004_01` |
| TST-004-02 | AC-004-02 | contract | `tests/features/004-provider-gateway/TST-004-02.rs` | fixture contract tests + mock provider | `cargo test --workspace tst_004_02` |
| TST-004-03 | AC-004-03 | contract | `tests/features/004-provider-gateway/TST-004-03.rs` | fixture contract tests + mock provider | `cargo test --workspace tst_004_03` |
| TST-004-04 | AC-004-04 | contract | `tests/features/004-provider-gateway/TST-004-04.rs` | fixture contract tests + mock provider | `cargo test --workspace tst_004_04` |
| TST-004-05 | AC-004-05 | contract | `tests/features/004-provider-gateway/TST-004-05.rs` | fixture contract tests + mock provider | `cargo test --workspace tst_004_05` |
| TST-004-06 | AC-004-06 | contract | `tests/features/004-provider-gateway/TST-004-06.rs` | fixture contract tests + mock provider | `cargo test --workspace tst_004_06` |
| TST-004-07 | AC-004-07 | contract | `tests/features/004-provider-gateway/TST-004-07.rs` | recorded-fixture contract tests | `cargo test --workspace tst_004_07` |
| TST-004-08 | AC-004-08 | contract | `tests/features/004-provider-gateway/TST-004-08.rs` | fuzzed stream parser tests | `cargo test --workspace tst_004_08` |
| TST-004-09 | AC-004-09 | contract | `tests/features/004-provider-gateway/TST-004-09.rs` | end-to-end mock provider | `cargo test --workspace tst_004_09` |
| TST-004-10 | AC-004-10 | contract | `tests/features/004-provider-gateway/TST-004-10.rs` | contract test | `cargo test --workspace tst_004_10` |
| TST-005-01 | AC-005-01 | contract | `tests/features/005-account-connections/TST-005-01.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_01` |
| TST-005-02 | AC-005-02 | contract | `tests/features/005-account-connections/TST-005-02.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_02` |
| TST-005-03 | AC-005-03 | contract | `tests/features/005-account-connections/TST-005-03.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_03` |
| TST-005-04 | AC-005-04 | contract | `tests/features/005-account-connections/TST-005-04.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_04` |
| TST-005-05 | AC-005-05 | contract | `tests/features/005-account-connections/TST-005-05.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_05` |
| TST-005-06 | AC-005-06 | contract | `tests/features/005-account-connections/TST-005-06.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_06` |
| TST-005-07 | AC-005-07 | contract | `tests/features/005-account-connections/TST-005-07.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_07` |
| TST-005-08 | AC-005-08 | contract | `tests/features/005-account-connections/TST-005-08.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_08` |
| TST-005-09 | AC-005-09 | contract | `tests/features/005-account-connections/TST-005-09.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_09` |
| TST-005-10 | AC-005-10 | contract | `tests/features/005-account-connections/TST-005-10.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_10` |
| TST-005-11 | AC-005-11 | contract | `tests/features/005-account-connections/TST-005-11.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_11` |
| TST-005-12 | AC-005-12 | contract | `tests/features/005-account-connections/TST-005-12.rs` | per-level fixtures + forced-failure fallback | `cargo test --workspace tst_005_12` |
| TST-005-13 | AC-005-13 | contract | `tests/features/005-account-connections/TST-005-13.rs` | per-level fixtures | `cargo test --workspace tst_005_13` |
| TST-005-14 | AC-005-14 | integration | `tests/features/005-account-connections/TST-005-14.rs` | forced-failure fallback test | `cargo test --workspace tst_005_14` |
| TST-005-15 | AC-005-15 | integration | `tests/features/005-account-connections/TST-005-15.rs` | two-account rotation test | `cargo test --workspace tst_005_15` |
| TST-005-16 | AC-005-16 | integration | `tests/features/005-account-connections/TST-005-16.rs` | source-client integrity test | `cargo test --workspace tst_005_16` |
| TST-005-17 | AC-005-17 | integration | `tests/features/005-account-connections/TST-005-17.rs` | release connectivity gate | `cargo test --workspace tst_005_17` |
| TST-006-01 | AC-006-01 | contract | `tests/features/006-agent-runtime/TST-006-01.rs` | deterministic replay + cancel test | `cargo test --workspace tst_006_01` |
| TST-006-02 | AC-006-02 | contract | `tests/features/006-agent-runtime/TST-006-02.rs` | deterministic replay + cancel test | `cargo test --workspace tst_006_02` |
| TST-006-03 | AC-006-03 | contract | `tests/features/006-agent-runtime/TST-006-03.rs` | deterministic replay + cancel test | `cargo test --workspace tst_006_03` |
| TST-006-04 | AC-006-04 | contract | `tests/features/006-agent-runtime/TST-006-04.rs` | deterministic replay + cancel test | `cargo test --workspace tst_006_04` |
| TST-006-05 | AC-006-05 | contract | `tests/features/006-agent-runtime/TST-006-05.rs` | deterministic replay + cancel test | `cargo test --workspace tst_006_05` |
| TST-006-06 | AC-006-06 | performance | `tests/features/006-agent-runtime/TST-006-06.rs` | context virtualization test | `cargo test --workspace tst_006_06` |
| TST-007-01 | AC-007-01 | integration | `tests/features/007-tool-registry-mcp-acp/TST-007-01.rs` | tool schema + MCP integration tests | `cargo test --workspace tst_007_01` |
| TST-007-02 | AC-007-02 | integration | `tests/features/007-tool-registry-mcp-acp/TST-007-02.rs` | tool schema + MCP integration tests | `cargo test --workspace tst_007_02` |
| TST-007-03 | AC-007-03 | integration | `tests/features/007-tool-registry-mcp-acp/TST-007-03.rs` | tool schema + MCP integration tests | `cargo test --workspace tst_007_03` |
| TST-007-04 | AC-007-04 | integration | `tests/features/007-tool-registry-mcp-acp/TST-007-04.rs` | tool schema + MCP integration tests | `cargo test --workspace tst_007_04` |
| TST-007-05 | AC-007-05 | contract | `tests/features/007-tool-registry-mcp-acp/TST-007-05.rs` | schema fuzz test | `cargo test --workspace tst_007_05` |
| TST-007-06 | AC-007-06 | integration | `tests/features/007-tool-registry-mcp-acp/TST-007-06.rs` | failure isolation test | `cargo test --workspace tst_007_06` |
| TST-008-01 | AC-008-01 | ui | `tests/features/008-permissions-sandbox-killswitch/TST-008-01.rs` | sandbox suite + kill-switch timing | `cargo test --workspace tst_008_01` |
| TST-008-02 | AC-008-02 | ui | `tests/features/008-permissions-sandbox-killswitch/TST-008-02.rs` | sandbox suite + kill-switch timing | `cargo test --workspace tst_008_02` |
| TST-008-03 | AC-008-03 | ui | `tests/features/008-permissions-sandbox-killswitch/TST-008-03.rs` | sandbox suite + kill-switch timing | `cargo test --workspace tst_008_03` |
| TST-008-04 | AC-008-04 | ui | `tests/features/008-permissions-sandbox-killswitch/TST-008-04.rs` | sandbox suite + kill-switch timing | `cargo test --workspace tst_008_04` |
| TST-008-05 | AC-008-05 | ui | `tests/features/008-permissions-sandbox-killswitch/TST-008-05.rs` | sandbox escape suite | `cargo test --workspace tst_008_05` |
| TST-008-06 | AC-008-06 | security | `tests/features/008-permissions-sandbox-killswitch/TST-008-06.rs` | kill-switch timing test | `cargo test --workspace tst_008_06` |
| TST-009-01 | AC-009-01 | ui | `tests/features/009-session-workspace-ui/TST-009-01.rs` | UI snapshot + virtualization test | `cargo test --workspace tst_009_01` |
| TST-009-02 | AC-009-02 | ui | `tests/features/009-session-workspace-ui/TST-009-02.rs` | UI snapshot + virtualization test | `cargo test --workspace tst_009_02` |
| TST-009-03 | AC-009-03 | ui | `tests/features/009-session-workspace-ui/TST-009-03.rs` | UI snapshot + virtualization test | `cargo test --workspace tst_009_03` |
| TST-009-04 | AC-009-04 | performance | `tests/features/009-session-workspace-ui/TST-009-04.rs` | virtualization performance test | `cargo test --workspace tst_009_04` |
| TST-009-05 | AC-009-05 | integration | `tests/features/009-session-workspace-ui/TST-009-05.rs` | session persistence test | `cargo test --workspace tst_009_05` |
| TST-010-01 | AC-010-01 | docs | `tests/features/010-embedded-browser-web-testing/TST-010-01.rs` | browser dock + responsive matrix | `cargo test --workspace tst_010_01` |
| TST-010-02 | AC-010-02 | docs | `tests/features/010-embedded-browser-web-testing/TST-010-02.rs` | browser dock + responsive matrix | `cargo test --workspace tst_010_02` |
| TST-010-03 | AC-010-03 | docs | `tests/features/010-embedded-browser-web-testing/TST-010-03.rs` | browser dock + responsive matrix | `cargo test --workspace tst_010_03` |
| TST-010-04 | AC-010-04 | docs | `tests/features/010-embedded-browser-web-testing/TST-010-04.rs` | browser dock + responsive matrix | `cargo test --workspace tst_010_04` |
| TST-010-05 | AC-010-05 | docs | `tests/features/010-embedded-browser-web-testing/TST-010-05.rs` | browser dock + responsive matrix | `cargo test --workspace tst_010_05` |
| TST-010-06 | AC-010-06 | docs | `tests/features/010-embedded-browser-web-testing/TST-010-06.rs` | browser dock + responsive matrix | `cargo test --workspace tst_010_06` |
| TST-010-07 | AC-010-07 | docs | `tests/features/010-embedded-browser-web-testing/TST-010-07.rs` | browser dock + responsive matrix | `cargo test --workspace tst_010_07` |
| TST-010-08 | AC-010-08 | docs | `tests/features/010-embedded-browser-web-testing/TST-010-08.rs` | browser dock + responsive matrix | `cargo test --workspace tst_010_08` |
| TST-010-09 | AC-010-09 | e2e | `tests/features/010-embedded-browser-web-testing/TST-010-09.rs` | end-to-end web demo | `cargo test --workspace tst_010_09` |
| TST-011-01 | AC-011-01 | integration | `tests/features/011-android-runtime/TST-011-01.rs` | AVD + physical-device matrix | `cargo test --workspace tst_011_01` |
| TST-011-02 | AC-011-02 | integration | `tests/features/011-android-runtime/TST-011-02.rs` | AVD + physical-device matrix | `cargo test --workspace tst_011_02` |
| TST-011-03 | AC-011-03 | integration | `tests/features/011-android-runtime/TST-011-03.rs` | AVD + physical-device matrix | `cargo test --workspace tst_011_03` |
| TST-011-04 | AC-011-04 | integration | `tests/features/011-android-runtime/TST-011-04.rs` | AVD + physical-device matrix | `cargo test --workspace tst_011_04` |
| TST-011-05 | AC-011-05 | integration | `tests/features/011-android-runtime/TST-011-05.rs` | AVD + physical-device matrix | `cargo test --workspace tst_011_05` |
| TST-011-06 | AC-011-06 | integration | `tests/features/011-android-runtime/TST-011-06.rs` | AVD + physical-device matrix | `cargo test --workspace tst_011_06` |
| TST-011-07 | AC-011-07 | integration | `tests/features/011-android-runtime/TST-011-07.rs` | AVD + physical-device matrix | `cargo test --workspace tst_011_07` |
| TST-011-08 | AC-011-08 | integration | `tests/features/011-android-runtime/TST-011-08.rs` | AVD + physical-device matrix | `cargo test --workspace tst_011_08` |
| TST-011-09 | AC-011-09 | e2e | `tests/features/011-android-runtime/TST-011-09.rs` | no-virtualization end-to-end | `cargo test --workspace tst_011_09` |
| TST-012-01 | AC-012-01 | e2e | `tests/features/012-ios-runtime/TST-012-01.rs` | simctl + remote-Mac demo | `cargo test --workspace tst_012_01` |
| TST-012-02 | AC-012-02 | e2e | `tests/features/012-ios-runtime/TST-012-02.rs` | simctl + remote-Mac demo | `cargo test --workspace tst_012_02` |
| TST-012-03 | AC-012-03 | e2e | `tests/features/012-ios-runtime/TST-012-03.rs` | simctl + remote-Mac demo | `cargo test --workspace tst_012_03` |
| TST-012-04 | AC-012-04 | e2e | `tests/features/012-ios-runtime/TST-012-04.rs` | simctl + remote-Mac demo | `cargo test --workspace tst_012_04` |
| TST-012-05 | AC-012-05 | e2e | `tests/features/012-ios-runtime/TST-012-05.rs` | simctl + remote-Mac demo | `cargo test --workspace tst_012_05` |
| TST-012-06 | AC-012-06 | e2e | `tests/features/012-ios-runtime/TST-012-06.rs` | remote-Mac end-to-end | `cargo test --workspace tst_012_06` |
| TST-013-01 | AC-013-01 | security | `tests/features/013-skills-marketplace/TST-013-01.rs` | skill load + trust tests | `cargo test --workspace tst_013_01` |
| TST-013-02 | AC-013-02 | security | `tests/features/013-skills-marketplace/TST-013-02.rs` | skill load + trust tests | `cargo test --workspace tst_013_02` |
| TST-013-03 | AC-013-03 | integration | `tests/features/013-skills-marketplace/TST-013-03.rs` | permission-escalation test | `cargo test --workspace tst_013_03` |
| TST-014-01 | AC-014-01 | e2e | `tests/features/014-agent-teams/TST-014-01.rs` | team orchestration demo | `cargo test --workspace tst_014_01` |
| TST-014-02 | AC-014-02 | e2e | `tests/features/014-agent-teams/TST-014-02.rs` | team orchestration demo | `cargo test --workspace tst_014_02` |
| TST-014-03 | AC-014-03 | e2e | `tests/features/014-agent-teams/TST-014-03.rs` | team orchestration demo | `cargo test --workspace tst_014_03` |
| TST-014-04 | AC-014-04 | e2e | `tests/features/014-agent-teams/TST-014-04.rs` | three-agent demo | `cargo test --workspace tst_014_04` |
| TST-015-01 | AC-015-01 | integration | `tests/features/015-automations/TST-015-01.rs` | headless automation run | `cargo test --workspace tst_015_01` |
| TST-015-02 | AC-015-02 | integration | `tests/features/015-automations/TST-015-02.rs` | headless automation run | `cargo test --workspace tst_015_02` |
| TST-015-03 | AC-015-03 | integration | `tests/features/015-automations/TST-015-03.rs` | missed-run test | `cargo test --workspace tst_015_03` |
| TST-016-01 | AC-016-01 | contract | `tests/features/016-office-documents/TST-016-01.rs` | round-trip fidelity fixtures | `cargo test --workspace tst_016_01` |
| TST-016-02 | AC-016-02 | contract | `tests/features/016-office-documents/TST-016-02.rs` | round-trip fidelity fixtures | `cargo test --workspace tst_016_02` |
| TST-016-03 | AC-016-03 | integration | `tests/features/016-office-documents/TST-016-03.rs` | template round-trip | `cargo test --workspace tst_016_03` |
| TST-017-01 | AC-017-01 | e2e | `tests/features/017-scientific-writing/TST-017-01.rs` | compiled paper demo | `cargo test --workspace tst_017_01` |
| TST-017-02 | AC-017-02 | e2e | `tests/features/017-scientific-writing/TST-017-02.rs` | compiled paper demo | `cargo test --workspace tst_017_02` |
| TST-017-03 | AC-017-03 | contract | `tests/features/017-scientific-writing/TST-017-03.rs` | citation fixture | `cargo test --workspace tst_017_03` |
| TST-018-01 | AC-018-01 | integration | `tests/features/018-code-intelligence/TST-018-01.rs` | symbol/call-graph queries | `cargo test --workspace tst_018_01` |
| TST-018-02 | AC-018-02 | integration | `tests/features/018-code-intelligence/TST-018-02.rs` | symbol/call-graph queries | `cargo test --workspace tst_018_02` |
| TST-018-03 | AC-018-03 | contract | `tests/features/018-code-intelligence/TST-018-03.rs` | scale fixture | `cargo test --workspace tst_018_03` |
| TST-019-01 | AC-019-01 | integration | `tests/features/019-voice-input/TST-019-01.rs` | local dictation test | `cargo test --workspace tst_019_01` |
| TST-019-02 | AC-019-02 | integration | `tests/features/019-voice-input/TST-019-02.rs` | network audit | `cargo test --workspace tst_019_02` |
| TST-020-01 | AC-020-01 | integration | `tests/features/020-packaging-updates-telemetry/TST-020-01.rs` | installer + update rollback | `cargo test --workspace tst_020_01` |
| TST-020-02 | AC-020-02 | integration | `tests/features/020-packaging-updates-telemetry/TST-020-02.rs` | installer + update rollback | `cargo test --workspace tst_020_02` |
| TST-020-03 | AC-020-03 | integration | `tests/features/020-packaging-updates-telemetry/TST-020-03.rs` | tampered-update test | `cargo test --workspace tst_020_03` |
| TST-022-01 | AC-022-01 | integration | `tests/features/022-custom-adapters/TST-022-01.rs` | custom adapter streaming + restart | `cargo test --workspace tst_022_01` |
| TST-022-02 | AC-022-02 | integration | `tests/features/022-custom-adapters/TST-022-02.rs` | custom adapter streaming + restart | `cargo test --workspace tst_022_02` |
| TST-022-03 | AC-022-03 | integration | `tests/features/022-custom-adapters/TST-022-03.rs` | custom adapter streaming + restart | `cargo test --workspace tst_022_03` |
| TST-022-04 | AC-022-04 | integration | `tests/features/022-custom-adapters/TST-022-04.rs` | restart persistence test | `cargo test --workspace tst_022_04` |
| TST-023-01 | AC-023-01 | e2e | `tests/features/023-degradation-continuity/TST-023-01.rs` | network-pull end-to-end | `cargo test --workspace tst_023_01` |
| TST-023-02 | AC-023-02 | e2e | `tests/features/023-degradation-continuity/TST-023-02.rs` | network-pull end-to-end | `cargo test --workspace tst_023_02` |
| TST-023-03 | AC-023-03 | e2e | `tests/features/023-degradation-continuity/TST-023-03.rs` | network-pull end-to-end | `cargo test --workspace tst_023_03` |
| TST-023-04 | AC-023-04 | e2e | `tests/features/023-degradation-continuity/TST-023-04.rs` | network-pull end-to-end | `cargo test --workspace tst_023_04` |
| TST-023-05 | AC-023-05 | e2e | `tests/features/023-degradation-continuity/TST-023-05.rs` | network-pull end-to-end | `cargo test --workspace tst_023_05` |
| TST-024-01 | AC-024-01 | docs | `tests/features/024-provider-connection-playbooks/TST-024-01.rs` | fixture defined in the feature plan | `cargo test --workspace tst_024_01` |
| TST-024-02 | AC-024-02 | docs | `tests/features/024-provider-connection-playbooks/TST-024-02.rs` | doc test + review | `cargo test --workspace tst_024_02` |
| TST-024-03 | AC-024-03 | contract | `tests/features/024-provider-connection-playbooks/TST-024-03.rs` | contract fixture | `cargo test --workspace tst_024_03` |
| TST-024-04 | AC-024-04 | security | `tests/features/024-provider-connection-playbooks/TST-024-04.rs` | secret scan | `cargo test --workspace tst_024_04` |
| TST-024-05 | AC-024-05 | ui | `tests/features/024-provider-connection-playbooks/TST-024-05.rs` | doc test + UI test | `cargo test --workspace tst_024_05` |
| TST-024-06 | AC-024-06 | docs | `tests/features/024-provider-connection-playbooks/TST-024-06.rs` | doc test + review | `cargo test --workspace tst_024_06` |
| TST-024-07 | AC-024-07 | docs | `tests/features/024-provider-connection-playbooks/TST-024-07.rs` | doc test + review | `cargo test --workspace tst_024_07` |

## Rules

- A test is `planned` until its file exists and the command passes; then update `status` to `done` and append evidence to `evidence-ledger.jsonl`.
- The next AI may rename a planned path if the crate layout requires it, but must keep the AC mapping and update this file.
- CI fails if an AC has no test entry.
