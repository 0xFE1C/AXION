# Gate G0 Report — Research

Date: 2026-12-01 · Status: **Draft for owner approval** · Phase: 0 Research
Template: seed §8.5 · Owner decision required: yes

## 1. What was completed

- SDD scaffold and operating rules: [.specs/README.md](../README.md), [AGENTS.md](../../AGENTS.md),
  [constitution](../constitution.md), [assumptions](../assumptions.md).
- Phase 0 findings R00–R14: [findings index](../research/findings/README.md). R00 baseline audit;
  R01–R14 cited research. R03 is documented-only (no credentials); R05/R06/R07 are in progress pending
  spikes; R11 is partial (fidelity unproven).
- [References registry](../research/references.md): REF-001…REF-102 with versions, licenses, and
  READ-ONLY marks. [Provider compliance map](../research/provider-compliance.md) refreshed for SIWC
  dynamic registration, Anthropic policy, Gemini consumer-login removal, and Copilot SDK.
- ADR drafts: [ADR-0001 license](../decisions/ADR-0001-license.md) (accepted provisional),
  [ADR-0002 crate layout](../decisions/ADR-0002-crate-layout.md) (proposed).
- Added under owner directive A-020: 23 feature specs, [backlog.json](../backlog.json),
  [architecture](../plan/architecture.md), and [delivery plan](../plan/delivery-plan.md).

## 2. Evidence

| Claim | Evidence |
| --- | --- |
| Workspace compiles | `cargo check --workspace` exit 0, 0 warnings, 33.32 s (2026-12-01) |
| SDD is internally consistent | `python3 scripts/validate_specs.py` → 23 features, 97 REQ, 132 AC, 115 tasks |
| Slint licensing | `cargo metadata`: GPL-3.0-only OR Royalty-free-2.0 OR Software-3.0; slint.dev terms accessed 2026-12-01 |
| Baseline defects | [R00 §8](../research/findings/R00-baseline-audit.md): 8 defects across MCP, codegraph, browser, Android, iOS, safety, storage, transcript |
| Test baseline | **Deferred to M0** by owner instruction (2026-12-01): Phase 0 does not gate on tests; no green claim is made |

## 3. Decisions made and assumptions added

- **ADR-0001 accepted provisionally:** Apache-2.0 + Slint Royalty-free 2.0, `AboutSlint` attribution
  (A-021). Ratify at G0.
- **Platforms provisional (A-019):** Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+.
- **Owner directive A-020:** this SDD is the authoritative build reference.
- **Git authorized (A-022):** repository `https://github.com/0xFE1C/AXION`; bootstrap pushed.
- **Owner action:** ratify license and platforms in writing.

## 4. Risks and unknowns

| Risk / unknown | Impact | Owner | Mitigation |
| --- | --- | --- | --- |
| No live provider verification | Green-level claims impossible | research | S-09 at G3; release gate |
| Anthropic L0/L1 policy-prohibited | Subscription reuse is ToS-risky | product | Default to L3; L1 only with disclosure |
| Gemini consumer path removed | Old ladder rows are dead | engineering | API-key/ACP paths; capability file |
| Browser/emulator performance unmeasured | 24 fps / <100 ms unproven | engineering | S-02/S-03/S-04 |
| Sandbox guarantees differ by OS | Weaker guarantee on macOS | security | Capability tiers; plain UI text |
| redb 2 majors behind | Key-encoding migration risk | engineering | Upgrade plan + fixtures |
| Test suite state unknown | Baseline may hide failures | engineering | Record per-crate results at M0 (owner deferred it during SDD authoring) |
| 8 baseline defects | Correctness debt | engineering | Fix under owning features after G3 |

## 5. What was blocked, what ships instead

```
Blocked: live provider verification during Phase 0
Tried: official docs, public source, prior research (2026-11-30), provider status pages
Result: no credential was used; all four providers remain "documented, not live-verified"
Ships instead: provider-compliance map + S-09 plan + capability-file design
User loses: a green connectivity claim at G0 (not promised)
Issue: to be filed at G3 (S-09), owner: research
```

```
Blocked: measured 24 fps / <100 ms input and 10k-message virtualization in Phase 0
Tried: official protocol docs, local code audit, frame-size estimate
Result: no spike was run; budgets remain hypotheses
Ships instead: S-01/S-02/S-03 briefs and the current frame contract
User loses: no performance guarantee at G0
Issue: S-01/S-02/S-03 at G3, owner: engineering
```

## 6. Open questions for the owner (max 5, each with a recommended default)

1. **Ratify ADR-0001 (license):** Apache-2.0 + Slint Royalty-free 2.0 with `AboutSlint` attribution.
   *Recommended default: yes.*
2. **Ratify platforms A-019:** Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (glibc 2.35+).
   *Recommended default: yes.*
3. **Release-blocking provider list for v1:** OpenAI, Anthropic, Gemini, Ollama, and OpenRouter.
   Copilot as `tolerated`; Token Harbor after decision #3. *Recommended default: this list.*
4. **Anthropic stance:** default to L3 (unmodified Claude Code binary) + API key; expose L1 only as an
   `unofficial` level with disclosure, never as the default. *Recommended default: yes.*
5. **G1 review order:** review specs 001–009 first (critical path), then 010–023 in batches.
   *Recommended default: this order.*

## 7. Proposed next phase

G1 — review the constitution, product docs, and 23 feature specs; resolve the `[NEEDS CLARIFICATION]`
items at G2. G3 then fixes architecture, ADRs, and spikes (S-01…S-12). No production feature code
before G3. No dates are estimated; the schedule is set at G4.

**Approval needed:** written G0 approval, including answers to §6.
