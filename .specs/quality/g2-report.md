# Gate G2 Report — Clarify

Date: 2026-12-01 · Status: **Approved** — owner decisions recorded 2026-12-01 · Phase: 2 Clarify · Approver: product owner

Scope: every `[NEEDS CLARIFICATION]` item and open decision across the 23 approved feature specs.
Rule: each item is resolved, or explicitly deferred to G3 with a recommended default (seed §1.6).

## 1. Resolved at G2 (recorded 2026-12-01)

| Item | Decision | Impact |
| --- | --- | --- |
| Default theme (#9) | Obsidian Dark; fix the onboarding selection mismatch | Snapshot baselines |
| Telemetry (#10) | Off by default; opt-in only; payload inspectable | Constitution Art. I |
| Languages (#12) | All 11 bundled locales first-class at launch | QA workload; NFR-002-04 added |
| Rotation/accounts (#5) | Rotate only on hard quota exhaustion; at least 2 accounts, max 5 provisional | REQ-005-07/AC-005-07/AC-005-15 updated |
| Release-blocking providers (#4, G0) | OpenAI, Anthropic, Gemini, Ollama, OpenRouter; Copilot tolerated | M3 scope |
| Anthropic stance (G0) | All ladder levels equal; ToS shown; disclosure mandatory | Provider UI |
| License (#1, G0) | Apache-2.0 + Slint Royalty-free 2.0 | ADR-0001 |
| Platforms (#2, G0) | A-019 | CI/sandbox/packaging |

## 2. Product decisions resolved (this G2 batch)

| Item | Decision | Gate |
| --- | --- | --- |
| Token Harbor (#3) | Deferred to G3; not on the v1 release list; custom-adapter escape hatch | G3 |
| Marketplace hosting (#8) | Curated Git registry with signed entries | G1/G2 closed |
| Remote Mac / cloud (#11) | Remote Mac over SSH in v1; cloud device MCP after M7 | G1/G2 closed |
| CPG scope (#13) | Bounded 3-layer CPG from R12; no interprocedural or taint analysis | G1/G2 closed |

## 3. Deferred to G3 (technical, with defaults)

| Item | Default | ADR |
| --- | --- | --- |
| Browser engine (#6) | Managed Chromium/CDP primary; installed-browser fallback | ADR-0010/0011 |
| Reference hardware (#7) | Owner supplies baseline; propose 8-core, 16 GB, 1080p | ADR-0003/0011 |
| Android CLI deprecation | Adapter now; switch to `android sdk`/`android emulator` | ADR-0012 |
| PPTX engine | Template-clone + render gate first | ADR-0014 |
| Voice engine | Local STT first; cloud opt-in | — |
| Distribution/signing (#14) | Decide at G3 | ADR-0017 |
| Provider CLI bundling (#15) | Detect only, no bundling | ADR-0007/0020 |
| Health probes (#16) | Opt-in network; 15-minute interval | ADR-0021/0022 |
| Sandbox strategy | Per-OS guarantee tiers (R09) | ADR-0009 |
| Shim rules/threat model | Loopback bearer + data rules | ADR-0023 |
| Adapter format | Declarative transforms | ADR-0024 |
| Queue/degradation policy | No-lost-turn, backoff | ADR-0025 |
| Sub-agent budgets | 50 steps, 100k tokens, 15 min; inherit parent cap | ADR-0004 |
| Checkpoint retention | Last 100 or 7 days | ADR-0004 |
| Dock detach/split | Resize + persist at M1; detach/split at M5 | — |

## 4. Recommendation

**Approved by the product owner on 2026-12-01** for all four decisions above. G2 is closed. The G3
batch is technical and can proceed with the defaults above unless the owner overrides them.

**Gate status: Approved for G2.** No production code starts before G3.