# Gate G5 (M8 Workflows) Report — 2026-12-02

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M8 — Workflows (`013-skills-marketplace`, `014-agent-teams`, `015-automations`)**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46792203663`](https://github.com/0xFE1C/AXION/actions/runs/46792203663) (`36c2d06f3d6b22b55ba9a6d1d4034f07f2b68aa2`, **9/9 jobs green on the first attempt across Linux, Windows, and macOS**)

> **Gate rule:** No M9 (`016-office-documents`, `017-scientific-writing` — XLSX/PPTX/DOCX/PDF engines with round-trip fidelity + Typst in-process scientific compiler & managed LaTeX with Typst fallback) production feature work starts until the product owner provides written approval of this G5 M8 report.

---

## 1. What Was Completed

All **15 M8 tasks** (`TASK-013-01`..`05`, `TASK-014-01`..`05`, `TASK-015-01`..`05`) covering **7 requirements** (`REQ-013-01`..`02`, `REQ-014-01`..`03`, `REQ-015-01`..`02`), **12 NFRs** (`NFR-013-01`..`04`, `NFR-014-01`..`04`, `NFR-015-01`..`04`), and **10 acceptance criteria** (`AC-013-01`..`03`, `AC-014-01`..`04`, `AC-015-01`..`03`) are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json) (**108/134** cumulative ACs passing across M0–M8), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl). Zero new third-party crates were added to `Cargo.lock` (wired existing `ring 0.17` for real Ed25519 signature verification and `tokio` `"net"` feature for loopback webhooks).

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **Feature `013` — Skills & Signed Marketplace** (`TASK-013-01`..`05`) | Authored normative [`013-skills-marketplace/plan.md`](../features/013-skills-marketplace/plan.md) aligning `ADR-0019`; built `crates/axion-services/src/skills_marketplace.rs`: open Agent Skills (`SKILL.md` + `resources/` + `scripts/`) validator & editor with `SkillLayoutViolation` + `fix_link` on schema errors (`REQ-013-01` §8), async on-demand loader (`tokio::fs`, path-traversal guard, `NFR-013-04`), real Ed25519 signing/verification (`ring::signature::ED25519` over canonical payload + SHA-256 digest, `SignatureVerification::{Verified, Revoked, UnverifiedReadOnly}`, `REQ-013-02` §8), mandatory install/update permission review & project-level trust gate (`NFR-013-03`), `OfflineMarketplaceCache`, and `SandboxedExecutor`-backed script runner that hard-denies and audits any privilege escalation in `TABLE_AUDIT_LOG` (`AC-013-03`) | `0c3e540`, `36c2d06` | [`f013_015-workflows.log`](evidence/m8/f013_015-workflows.log) | DONE |
| **Feature `014` — Multi-Agent Teams & Worktrees** (`TASK-014-01`..`05`) | Authored normative [`014-agent-teams/plan.md`](../features/014-agent-teams/plan.md); built `crates/axion-services/src/team_orchestrator.rs`: `OrchestrationPattern::{Sequential, Parallel, Supervisor}` team definitions with visible `TeamSubstitution` fallback notices (`REQ-014-01` §8), workspace isolation detection (`IsolatedGitWorktrees` vs `SerializedNonGitFallback` warning `REQ-014-02` §8), real per-agent `GitWorktreeManager` lanes (`NFR-014-01`), mandatory human checkpoints (`TABLE_APPROVAL_QUEUE`), USD / conservative token budget caps stopping the team (`NFR-014-02`, `REQ-014-03` §8), `tokio::spawn` panic crash isolation (`NFR-014-03`), zero silent merges, and `review_and_merge_lane` surfacing real merge conflicts (`MergeDecisionOutcome::ConflictSurfaced`, `NFR-014-04`) | `0c3e540`, `36c2d06` | [`f013_015-workflows.log`](evidence/m8/f013_015-workflows.log), [`m8-mission-control-workflows.png`](evidence/m8/m8-mission-control-workflows.png) | DONE |
| **Feature `015` — Headless Automations** (`TASK-015-01`..`05`) | Authored normative [`015-automations/plan.md`](../features/015-automations/plan.md); built `crates/axion-services/src/automation_engine.rs`: all 5 triggers (`Schedule`, `FileChange`, `GitEvent`, real loopback HTTP POST `LocalWebhookServer` with `X-Idempotency-Key` dedup, `Manual`), strict `HeadlessPermissionProfile` cap + revocation enforcement with audit denial (`NFR-015-01`), exponential retry backoff (`NFR-015-02`), durable `redb` (`TABLE_AUTOMATIONS`/`TABLE_AUTOMATION_RUNS`) + restart-persistent state (`NFR-015-03`), unavailable-trigger queuing (`REQ-015-01` §8), notification-failure unread in-app fallback (`REQ-015-02` §8), sibling failure isolation (`NFR-015-04`), and missed-run catch-up on next launch handling backward clock/DST skew (`AC-015-03`) | `0c3e540`, `36c2d06` | [`f013_015-workflows.log`](evidence/m8/f013_015-workflows.log) | DONE |
| **M8 Exit Verification, Mission Control UI Demo & G5 Report** | Rendered live **Mission Control** (`AppWindow` / `MissionControlView`) displaying pending merge & Ed25519 skill review cards (`Needs your action`), live 3-agent team budget/status (`Running`), and shipped 3-agent feature + headless missed-run automation (`Delivery history`) -> visually verified [`m8-mission-control-workflows.png`](evidence/m8/m8-mission-control-workflows.png); fresh debug binary (`target/debug/axion-app`, `639M`), full local workspace suite (**154/154 passed**), 3-OS CI confirmation (**9/9 green** on first attempt), and this G5 Gate Report | *(this commit)* | [`m8-local-demo.log`](evidence/m8/m8-local-demo.log), [`m8-final-ci.json`](evidence/m8/m8-final-ci.json), [`m8-mission-control-workflows.png`](evidence/m8/m8-mission-control-workflows.png) | DONE |

---

## 2. M8 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green, first attempt)**

Verified on GitHub Actions run [`46792203663`](https://github.com/0xFE1C/AXION/actions/runs/46792203663) (`36c2d06f3d6b22b55ba9a6d1d4034f07f2b68aa2`, full JSON record in [`m8-final-ci.json`](evidence/m8/m8-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** (`13s`) | [Job `143157182025`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157182025) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** (`5s`) | [Job `143157182082`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157182082) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** (`21s`) | [Job `143157182033`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157182033) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** (`1m34s`) | [Job `143157181687`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157181687) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** (`21s`) | [Job `143157182363`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157182363) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** (`18s`) | [Job `143157182145`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157182145) |
| Test (`linux`) | `ubuntu-latest` | **PASS** (`6m12s`) | [Job `143157182089`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157182089) |
| Test (`windows`) | `windows-latest` | **PASS** (`12m10s`) | [Job `143157182112`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157182112) |
| Test (`macos`) | `macos-latest` | **PASS** (`7m34s`) | [Job `143157182086`](https://github.com/0xFE1C/AXION/actions/runs/46792203663/job/143157182086) |

**Local M8 final fresh verification on `36c2d06`** ([`m8-local-demo.log`](evidence/m8/m8-local-demo.log), host: Arch Linux x86_64, 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`639M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `image`, `slint`.
- Zero new third-party crates in `Cargo.lock` (only `+1` edge wiring existing `ring 0.17` to `axion-services`).
- `cargo test -j 4 --workspace --no-fail-fast`: **154 passed, 0 failed, 0 ignored** across 78 test binaries (up from 144 in M7, 138 in M6, 129 in M5, 120 in M4, 113 in M3, 79 in M2, 64 in M1, 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 allowed transitive `unmaintained` warnings).

### 2.2 M8 Exit Criteria Verification (`milestones.md`) — **PASS**

Exit criterion: *"A three-agent team ships a feature; a scheduled automation runs headless"* (all 10 Feature `013`/`014`/`015` ACs verified in [`f013_015-workflows.log`](evidence/m8/f013_015-workflows.log) and [`m8-local-demo.log`](evidence/m8/m8-local-demo.log)):

1. **`TST-013-01` (`AC-013-01`, `REQ-013-01`, `NFR-013-04`):** Validates open Agent Skills folder layout (`SKILL.md` + `resources/` + `scripts/`), verifies async on-demand loading via `tokio::fs` + path-traversal rejection, and confirms malformed/missing-frontmatter skills are disabled cleanly with structured `SkillLayoutViolation` + `fix_link` (`REQ-013-01` §8).
2. **`TST-013-02` (`AC-013-02`, `REQ-013-02`, `NFR-013-01..03`, `ADR-0019`):** Generates a real PKCS#8 Ed25519 keypair via `ring`, signs a marketplace skill manifest + payload digest, verifies `SignatureVerification::Verified`, requires explicit install/update review (`review_approved = true`) and project-level trust before installation, enforces `UnverifiedReadOnly` inspection-only on tampered/unsigned packages (`REQ-013-02` §8), serves offline metadata from `OfflineMarketplaceCache`, and executes skill scripts strictly inside `SandboxedExecutor`.
3. **`TST-013-03` (`AC-013-03`, `REQ-013-02`, `NFR-013-02`):** Attempts a skill script invoking an undeclared/disallowed capability (`NetworkExternal` / `WriteShell` beyond granted `ReadShell`), verifies immediate hard denial (`SkillError::PermissionEscalationDenied`) with zero script execution, and confirms the denial event is persisted in `TABLE_AUDIT_LOG`.
4. **`TST-014-01` (`AC-014-01`, `REQ-014-01`):** Validates team definitions across `Sequential`, `Parallel`, and `Supervisor` orchestration patterns, checks role/goal/tool/model binding, and verifies missing models/tools produce explicit visible `TeamSubstitution` fallback notices rather than failing silently (`REQ-014-01` §8).
5. **`TST-014-02` (`AC-014-02`, `REQ-014-02`, `NFR-014-01`, `NFR-014-04`):** Spawns real isolated `git worktree` lanes in a temporary repo, confirms zero silent merges occur prior to explicit review approval, merges clean lanes onto `main`, intentionally induces a conflicting edit on a shared file and confirms `MergeDecisionOutcome::ConflictSurfaced` (never auto-resolves), cleans up worktrees, and verifies `SerializedNonGitFallback` with explicit warning on a non-git directory (`REQ-014-02` §8).
6. **`TST-014-03` (`AC-014-03`, `REQ-014-03`, `NFR-014-02..03`):** Verifies live team status/cost/mailbox tracking, enforces both explicit USD cap and conservative token cap (`REQ-014-03` §8) stopping remaining agents when breached, and proves a panicking agent task (`tokio::spawn` crash) is isolated so sibling agents still complete and surface their diffs cleanly.
7. **`TST-014-04` (`AC-014-04`, [`m8-mission-control-workflows.png`](evidence/m8/m8-mission-control-workflows.png)):** End-to-end M8 exit demo: 3-agent squad (`Planner`, `Coder`, `Reviewer`) executes in 3 isolated `git worktree` lanes under a `$2.00` cap with human checkpoint + merge review approval, ships `docs/design.md`, `src/search.rs`, and `docs/qa-checklist.md` onto `main`, runs a headless `Nightly Security & Spec Audit` scheduled automation alongside it (`redb`-persisted), and renders live **Mission Control** (`AppWindow` / `MissionControlView`, visually inspected crisp at `1280x980` with zero clipping).
8. **`TST-015-01` (`AC-015-01`, `REQ-015-01`, `NFR-015-01`):** Exercises all 5 trigger kinds (`Schedule`, `FileChange`, `GitEvent`, live loopback HTTP POST `LocalWebhookServer` with `X-Idempotency-Key` deduplication, and `Manual`), enforces strict `HeadlessPermissionProfile` ceiling + revocation denial logged to `TABLE_AUDIT_LOG`, and queues runs cleanly when a trigger source is unavailable (`REQ-015-01` §8).
9. **`TST-015-02` (`AC-015-02`, `REQ-015-02`, `NFR-015-02..04`):** Verifies durable run history persisting across engine restarts (`redb` + JSON state), exponential retry backoff (`base * 2^(attempt-1)`), unread in-app notice fallback when OS notifications fail (`REQ-015-02` §8), and sibling failure isolation so one failing automation never disrupts healthy automations.
10. **`TST-015-03` (`AC-015-03`, `REQ-015-01`, `REQ-015-02`):** Simulates missed scheduled runs while the app was closed across `RunOnceOnLaunch`, `SkipMissed`, and `CatchUpBounded` policies, verifies deterministic catch-up execution on relaunch, and confirms backward clock / DST skew never causes duplicate or infinite catch-up loops.

---

## 3. Risks, Unknowns & Blocked Capabilities

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Remote signed marketplace Git registry hosting** | Public curated AXION skills registry repo & signing key rotation ceremony are scheduled for release packaging (`M11`). | `skills_marketplace.rs` implements full `ADR-0019` Ed25519 verification (`ring`), key revocation list checking, offline metadata caching, and mandatory review gates ready to point at the production registry URL in `M11`. | Engineering |
| **Background OS daemon / login-item registration for closed-app schedules** | Headless schedules execute in-process while AXION is open and reconcile missed runs on relaunch (`AC-015-03`). Native OS launchd/systemd/Task Scheduler background registration ties into installer packaging (`M11`). | `MissedRunPolicy` (`RunOnceOnLaunch`, `SkipMissed`, `CatchUpBounded`) guarantees missed scheduled windows while closed are cleanly caught up on launch; optional OS background login-agent integration deferred to `020-packaging-updates-telemetry` (`M11`). | Engineering |

```
Blocked: Local `cargo-deny` execution on the Arch Linux developer host
Tried: Local PATH check (`command -v cargo-deny`); Arch system Rust package omits `cargo-deny`.
Result: `cargo deny check` runs in GitHub Actions CI rather than locally.
Ships instead: `cargo-deny` runs on every push/PR in CI and passed cleanly (Job 143157182363 in Run 46792203663).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

---

## 4. Open Questions for the Product Owner

1. **Gate G5 (M8) Sign-off & M9 Authorization:** Do you approve exiting **M8 — Workflows** and starting **M9 — Documents and science** ([`016-office-documents`](../features/016-office-documents/spec.md), [`017-scientific-writing`](../features/017-scientific-writing/spec.md) — 10 tasks, 4 requirements, 6 ACs: XLSX/PPTX/DOCX/PDF creation & in-place editing with preview & round-trip fidelity fixtures, plus Typst in-process scientific compilation with 50-citation BibTeX/CSL resolution, figures, linting, templates, and managed LaTeX with Typst fallback)?
   - **Recommended default:** Approve G5 (M8) and authorize M9.
2. **M9 Engine & Supply-Chain Strategy (`ADR-0014` & `ADR-0015`):** Should M9 implement native Rust office/document engines (`rust_xlsxwriter` + `calamine` for XLSX formulas/charts, OOXML surgical ZIP/XML preservation & template-clone for DOCX/PPTX preserving unmodified parts byte-for-byte, `lopdf` for PDF structure/forms/merge/extract with optional external `pdfium`/LibreOffice/OCR adapter hooks, never linking GPL Pandoc/LibreOffice) and native Typst/BibTeX/CSL scientific compilation (`hayagriva` / CSL formatting + Typst preview & PDF emission + offline-pinned Tectonic/system-TeX adapter with transparent LaTeX-to-Typst conversion helper & loss report), verifying all 6 ACs (`AC-016-01..03`, `AC-017-01..03`) deterministically across 3-OS CI with real round-trip fixtures, a 50-citation compiled paper, and live preview snapshots — keeping `cargo deny check` and `cargo audit` 100% green?
   - **Recommended default:** Yes — pure permissive-license Rust crates (`MIT`/`Apache-2.0`) passing `cargo deny` on 3-OS CI, byte-preserving OOXML/PDF edits, real 50-citation CSL bibliography + Typst paper compilation, and clean CLI-boundary adapters (never linking GPL) for optional LibreOffice/Tectonic/Pandoc.

---

## 5. Proposed Next Phase

- **Next milestone:** **M9 — Documents and science** (per [`.specs/plan/milestones.md`](../plan/milestones.md), exit criterion: *"Agent produces XLSX, PPTX, PDF, and a compiled paper with citations"*):
  - **Feature `016-office-documents` (`TASK-016-01`..`05`, `AC-016-01`..`03`):** XLSX (formulas, charts), PPTX (template-clone preserving styles/charts), DOCX (unmodified-content preservation), PDF (fill, merge, extract, optional OCR hook), in-app preview matching saved file, and round-trip fidelity fixtures (`ADR-0014`).
  - **Feature `017-scientific-writing` (`TASK-017-01`..`05`, `AC-017-01`..`03`):** Typst in-app compilation with live preview, BibTeX/CSL citations (verified with 50-citation fixture), figures, reference linting, reproducible templates, offline managed LaTeX adapter (`Tectonic`/system TeX, auto-download disabled), and transparent LaTeX-to-Typst conversion helper with documented loss (`ADR-0015`).
