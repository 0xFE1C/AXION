# Feature Catalog

Generated from `backlog.json`. Statuses reflect the current backlog.

| ID | Feature | Milestone | Depends on | Status | Spec |
| --- | --- | --- | --- | --- | --- |
| 001 | App shell and design system | M0 | - | spec-approved | [001-app-shell-design-system](001-app-shell-design-system/spec.md) |
| 002 | Onboarding and settings | M0 | 001 | spec-approved | [002-onboarding-settings](002-onboarding-settings/spec.md) |
| 003 | Storage (redb) | M0 | - | spec-approved | [003-storage-redb](003-storage-redb/spec.md) |
| 004 | Provider gateway | M1 | 003 | spec-approved | [004-provider-gateway](004-provider-gateway/spec.md) |
| 005 | Account connections and subscription modes | M3 | 004, 021 | spec-approved | [005-account-connections](005-account-connections/spec.md) |
| 006 | Agent runtime | M2 | 003, 004, 008 | spec-approved | [006-agent-runtime](006-agent-runtime/spec.md) |
| 007 | Tool registry, MCP, and ACP | M3 | 006, 008 | spec-approved | [007-tool-registry-mcp-acp](007-tool-registry-mcp-acp/spec.md) |
| 008 | Permissions, sandbox, and kill switch | M2 | - | spec-approved | [008-permissions-sandbox-killswitch](008-permissions-sandbox-killswitch/spec.md) |
| 009 | Session workspace UI | M1 | 001, 003, 004 | spec-approved | [009-session-workspace-ui](009-session-workspace-ui/spec.md) |
| 010 | Embedded browser and web testing | M5 | 007, 008, 009 | spec-approved | [010-embedded-browser-web-testing](010-embedded-browser-web-testing/spec.md) |
| 011 | Android runtime (no Android Studio) | M6 | 007, 008, 009 | spec-approved | [011-android-runtime](011-android-runtime/spec.md) |
| 012 | iOS runtime | M7 | 007, 008, 009 | spec-approved | [012-ios-runtime](012-ios-runtime/spec.md) |
| 013 | Skills and marketplace | M8 | 007 | spec-approved | [013-skills-marketplace](013-skills-marketplace/spec.md) |
| 014 | Agent teams | M8 | 006, 008 | spec-approved | [014-agent-teams](014-agent-teams/spec.md) |
| 015 | Automations | M8 | 006, 008 | spec-approved | [015-automations](015-automations/spec.md) |
| 016 | Office and documents | M9 | 007, 008 | spec-approved | [016-office-documents](016-office-documents/spec.md) |
| 017 | Scientific writing | M9 | 016 | spec-approved | [017-scientific-writing](017-scientific-writing/spec.md) |
| 018 | Code intelligence | M10 | 007 | spec-approved | [018-code-intelligence](018-code-intelligence/spec.md) |
| 019 | Voice input | M10 | 001, 006 | spec-approved | [019-voice-input](019-voice-input/spec.md) |
| 020 | Packaging, updates, and telemetry | M11 | - | spec-approved | [020-packaging-updates-telemetry](020-packaging-updates-telemetry/spec.md) |
| 021 | Connectivity shim | M3 | 004 | deferred | [021-connectivity-shim](021-connectivity-shim/spec.md) |
| 022 | Custom adapters | M3 | 004 | spec-approved | [022-custom-adapters](022-custom-adapters/spec.md) |
| 023 | Degradation and continuity | M4 | 004, 005, 006 | spec-approved | [023-degradation-continuity](023-degradation-continuity/spec.md) |
| 024 | Provider connection playbooks | M3 | 005, 021 | spec-approved | [024-provider-connection-playbooks](024-provider-connection-playbooks/spec.md) |
