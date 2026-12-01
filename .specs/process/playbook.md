# Playbook — How to Execute the SDD

This is the operating manual for any AI or human implementing AXION. It turns the documents in
`.specs/` into a repeatable loop. Follow it exactly; deviations need an ADR.

## 1. Session start

1. Read [README.md](../README.md) read order, then [handoff.md](handoff.md). At minimum: AGENTS.md,
   constitution, assumptions, the target feature `spec.md`, `plan.md`, `tasks.md`, and the
   [test plan](../quality/test-plan.md) entries for its ACs.
2. Implementation sessions only (after G3): run `cargo check --workspace`. If it fails, stop and triage. During SDD authoring, do not run builds or tests; they are M0 work.
3. Locate the next task: the lowest-numbered `PENDING` task in [backlog.json](../backlog.json) whose
   dependencies are `DONE` and whose gate is approved.
4. Confirm the gate for that task is approved. If the gate is not approved, do not write
   production code; work on the gate deliverable instead.

## 2. One task, end to end

**Phase A — Contracts and failing tests.** Write or update the failing test that proves the task's
acceptance criterion. Cite `AC-<feature>-<nn>` in the test name.

**Phase B — Preferred implementation.** Implement the primary path behind a port trait.

**Phase C — Fallback and degradation.** Implement the boring fallback and the degradation behavior
named in the spec's *Path when blocked*.

**Phase D — Integration and UI.** Wire UI through `slint::invoke_from_event_loop`; never block the
UI thread.

**Phase E — Hardening and evidence.** `cargo fmt --check`; `cargo clippy --workspace --all-targets
-- -D warnings`; `cargo test`; update traceability; attach evidence (test output, screenshot, or
recording).

Update `backlog.json` (`status`, `verify_cmd`, `evidence`), set the AC test to `done`, append a row to
[`evidence-ledger.jsonl`](../quality/evidence-ledger.jsonl), and commit with the task ID. Do not mark
`DONE` without a passing command and a ledger row.

## 3. Gates

At each gate, stop and publish a Gate Report using the seed §8.5 template, then wait for written
approval.

| Gate | Deliverable to review | Exit rule |
| --- | --- | --- |
| G0 | Research findings, references registry, provider map, ADR-0001/0002 drafts | Every finding has evidence + access dates; every provider has an L0–L5 map |
| G1 | Constitution, product docs, feature specs with ACs | Every feature has a spec; no requirement without an AC |
| G2 | Resolved `[NEEDS CLARIFICATION]` | Every open question answered or explicitly deferred with owner |
| G3 | Architecture, delivery plan, data model, contracts, ADRs, spike briefs, threat model | Constitution check passes; risky choices have ADRs |
| G4 | `backlog.json` validated, milestone-to-task mapping | Every task has dependencies, gate, priority, verify_cmd |
| G5 | Milestone demo | All milestone exit criteria met on three OSes |
| G6 | Release checklist, SBOM, signing | Every listed provider green; threat-model items closed |

## 4. Spec changes

If implementation reveals a spec error: edit the spec, then the plan, then the tasks, then the code
— in one reviewable change. If code and spec disagree, the spec wins until formally changed.

## 5. Blocked work

Any time a capability appears unavailable, produce the AGENTS.md blocked-report block. "Tried"
must list the ladder levels or workarounds with evidence links. "Ships instead" must be a real,
shipped path. An issue ID is mandatory.

## 6. Definition of done

- **Task:** code, tests, docs, and traceability updated; fmt and clippy clean; AC demonstrated with
  evidence.
- **Feature:** all ACs pass on Windows, macOS, and Linux; threat-model items closed; user docs
  written; performance budgets measured.

## 7. Shared rules

- Conventional commits, one task per commit, task ID in the subject (e.g. `feat(storage): … (T003-01)`).
- Small pull requests; each references its task and acceptance criteria.
- Never commit secrets; never log secrets; redact in evidence.
- Never run cloned reference code; never open issues/PRs in third-party repositories.
