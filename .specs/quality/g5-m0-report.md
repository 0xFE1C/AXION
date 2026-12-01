# Gate G5 (M0 Foundations) Report — 2026-12-01

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M0 — Foundations (`M0-01` through `M0-12`)**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46592166899`](https://github.com/0xFE1C/AXION/actions/runs/46592166899) (`33c1410f22e885ebe6d54ed95292ba28344e3c42`, **9/9 jobs green across Linux, Windows, and macOS**)

> **Gate rule:** No M1 production feature work starts until the product owner provides written approval of this G5 M0 report.

---

## 1. What Was Completed

All 12 M0 tasks from [`.specs/plan/m0-tasks.md`](../plan/m0-tasks.md) are complete, verified by passing commands, and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl):

| Task | Scope | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **M0-01** | Pin Rust toolchain (`rust-toolchain.toml`: `1.100.0`, `rustfmt`, `clippy`) | `232f8da` | [`m0-01-toolchain.txt`](evidence/m0-01-toolchain.txt) | DONE |
| **M0-02** | Format, lint, and supply-chain policy (`rustfmt.toml`, `clippy.toml`, `deny.toml` allowing `LicenseRef-Slint-Royalty-free-2.0`; eliminated 9 transitive `heapless` unsound advisories via `postcard` `default-features = false`) | `bfa38f3` (+ `0967791`, `8a7fcff`, `25900e7`) | [`m0-02-lint-policy.txt`](evidence/m0-02-lint-policy.txt) | DONE |
| **M0-03** | Three-OS CI matrix (`.github/workflows/ci.yml`: Linux, Windows, macOS tests + fmt, clippy, SDD validator, `cargo-deny`, `cargo-audit`, log artifacts) | `d0fb4f7` | [`m0-03-ci-matrix.txt`](evidence/m0-03-ci-matrix.txt), [`m0-12-final-ci.json`](evidence/m0-12-final-ci.json) | DONE |
| **M0-04** | Full baseline test run (35/35 passing), baseline report, and GitHub Issues [#1](https://github.com/0xFE1C/AXION/issues/1)–[#8](https://github.com/0xFE1C/AXION/issues/8) for all 8 R00 §8 defects | `95cef08` | [`baseline-test-report.md`](baseline-test-report.md), [`m0-04-baseline-tests.log`](evidence/m0-04-baseline-tests.log) | DONE |
| **M0-05** | Nine-theme + System Sync (light & dark) snapshot harness (`10` PNGs in [`tests/ui_snapshots/`](../../tests/ui_snapshots/)) and WCAG 2.1 AA contrast & `< 100 ms` live-switch checks | `51b4f4b` | [`m0-05-contrast-report.md`](evidence/m0-05-contrast-report.md), [`m0-05-theme-snapshots.log`](evidence/m0-05-theme-snapshots.log) | DONE |
| **M0-06** | Spike S-01: Slint `ListView` virtualization in `ui/WorkbenchView.slint`, `TST-009-01`, and standalone 10k-row benchmark (`spikes/s01-transcript-virtualization/`); closed Issue [#8](https://github.com/0xFE1C/AXION/issues/8) | `5f4bc8c` | [`S-01.md`](../plan/spikes/S-01.md), [`s01-benchmark.log`](evidence/s01/s01-benchmark.log), [`tst-009-01.log`](evidence/s01/tst-009-01.log) | DONE |
| **M0-07** | Spike S-07: `redb` single-pass envelope codec, mandatory synced pre-migration backup (with Windows lock + `FlushFileBuffers` fixes `8d640db`, `a028f0b`), forced-kill (`Child::kill()`) 5-point crash matrix, corrupt-segment quarantine, and 100k-message search; closed Issue [#7](https://github.com/0xFE1C/AXION/issues/7) | `c254fe2` (+ `8d640db`, `a028f0b`) | [`S-07.md`](../plan/spikes/S-07.md), [`s07-storage.log`](evidence/s07/s07-storage.log) | DONE |
| **M0-08** | Spike S-08: Token-free provider wire fixtures (`tests/fixtures/providers/`), byte-buffered UTF-8 SSE framing, CRLF normalization (`.gitattributes`, `a028f0b`), synchronous frame parsers with raw-payload errors, and 12,000-eval fuzz suite | `e891d06` (+ `a028f0b`) | [`S-08.md`](../plan/spikes/S-08.md), [`s08-providers.log`](evidence/s08/s08-providers.log) | DONE |
| **M0-09** | ADR-0002 Stage 1: Extracted `crates/axion-ui` and transitional `crates/axion-services`, inverted `axion-storage -> axion-core`, added hexagonal port traits in `axion-core::ports`, enabled `[lints] workspace = true` on `axion-app`, and added `core-boundary` CI job | `92ce015` | [`m0-09-deps-before.txt`](evidence/m0-09-deps-before.txt), [`m0-09-deps-after.txt`](evidence/m0-09-deps-after.txt), [`m0-09-workspace-tests.log`](evidence/m0-09-workspace-tests.log) | DONE |
| **M0-10** | ADR-0001 Option B: Rendered `AboutSlint` widget in `ui/SplashWindow.slint`, verified with headless software screenshot, and generated [`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md) containing verbatim Slint Royalty-free 2.0 text | `5126bca` | [`m0-10-splash-about-slint.png`](evidence/m0-10-splash-about-slint.png), [`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md) | DONE |
| **M0-11** | Rewrote all 13 broken relative links in `docs/research/01–04*.md` to canonical `.specs/` and `crates/axion-services/` paths; `validate_specs.py` now reports 0 errors and 0 warnings | `46bc0f7` | [`m0-11-validator.log`](evidence/m0-11-validator.log) | DONE |
| **M0-12** | Fresh debug build (`target/debug/axion-app`), full local verification suite (52/52 tests, fmt, clippy, audit, validator), 3-OS CI confirmation (9/9 green), and this G5 Gate Report | *(this commit)* | [`m0-12-local-demo.log`](evidence/m0-12-local-demo.log), [`m0-12-final-ci.json`](evidence/m0-12-final-ci.json) | DONE |

---

## 2. M0 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix (Exit Criterion #1) — **PASS (9/9 jobs green)**

Verified on GitHub Actions run [`46592166899`](https://github.com/0xFE1C/AXION/actions/runs/46592166899) (`33c1410f22e885ebe6d54ed95292ba28344e3c42`, full JSON record in [`m0-12-final-ci.json`](evidence/m0-12-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** | [Job `142454140652`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454140652) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** | [Job `142454141085`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454141085) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** | [Job `142454140785`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454140785) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** | [Job `142454141112`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454141112) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** | [Job `142454140894`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454140894) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** | [Job `142454140970`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454140970) |
| Test (`linux`) | `ubuntu-latest` | **PASS** | [Job `142454141211`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454141211) |
| Test (`windows`) | `windows-latest` | **PASS** | [Job `142454140908`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454140908) |
| Test (`macos`) | `macos-latest` | **PASS** | [Job `142454140853`](https://github.com/0xFE1C/AXION/actions/runs/46592166899/job/142454140853) |

**Local M0-12 fresh verification** ([`m0-12-local-demo.log`](evidence/m0-12-local-demo.log), host: Arch Linux x86_64, AMD Ryzen 5 5600H 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates).
- `cargo test --workspace --no-fail-fast`: **52 passed, 0 failed, 0 ignored**.
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 transitive `unmaintained` warnings with no upstream fix: `bincode`, `chrono`, `pin-utils`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`).

### 2.2 Nine Themes, Snapshots, and Contrast (Exit Criterion #2) — **PASS**

- **Live switch timing (`AC-001-02`, `NFR-001-01`):** 48–54 ms across all 10 resolved variants (8 palettes + System Sync Dark & Light) under unoptimized debug CPU software rendering (`< 100 ms` budget).
- **WCAG 2.1 AA contrast (`AC-001-06`, `NFR-001-04`):**
  - Body text (`text-primary`, `text-secondary` over canvas/surface/elevated): **7.13:1 – 17.85:1** across all 9 themes (exceeds WCAG AAA 7.0:1).
  - Primary action fills (`on-accent / action-fill`): **4.70:1 – 12.71:1** across all 9 themes (PASS `>= 4.5:1`).
  - Muted metadata captions (`text-muted / bg-surface`): **3.68:1 – 5.43:1** (PASS `>= 3.0:1` UI/large-text; 6 themes fall between 3.68:1 and 4.26:1 rather than 4.5:1 normal text — documented transparently in [`m0-05-contrast-report.md`](evidence/m0-05-contrast-report.md)).
- **Baseline snapshots:** 10 rendered PNGs committed in [`tests/ui_snapshots/`](../../tests/ui_snapshots/) and visually inspected.

### 2.3 Storage Crash Recovery, Migrations, and 100k Search (Exit Criterion #3 & S-07) — **PASS**

- **Forced-kill crash matrix (`TST-003-06`):** Real OS child process terminated with `Child::kill()` (`SIGKILL` / `TerminateProcess`) across 5 commit points `[1, 5, 17, 42, 100]` recovered with **0 lost committed turns** and **0 corrupt segments** on Linux, macOS, and Windows.
- **Migration backup & rollback (`TST-003-01`):** Synced file backup taken while the `redb` handle is closed (verified on Windows mandatory locks and `FlushFileBuffers`); failing migration rolls back cleanly to v1; unwritable backup directory aborts without mutating the database.
- **Corrupt segment quarantine (`TST-003-02`):** Corrupted sequence quarantined with `AXION_ERR_STORAGE_CORRUPT` while intact events rebuild cleanly.
- **100,000-message cross-session search (`TST-003-04`, debug build):** **p50 = 39.05 ms, p95 = 75.56 ms, p99 = 76.82 ms, max = 76.82 ms** (`< 200 ms` p95 budget), plus linear-scan fallback verified.

### 2.4 Baseline Report & R00 §8 Defect Disposition (Exit Criterion #4) — **PASS**

- Full baseline report published at [`.specs/quality/baseline-test-report.md`](baseline-test-report.md).
- All 8 defects from [`.specs/research/findings/R00-baseline-audit.md`](../research/findings/R00-baseline-audit.md) §8 tracked as GitHub Issues:
  - **Closed in M0 (2):** Issue [#7](https://github.com/0xFE1C/AXION/issues/7) (Storage — resolved in M0-07), Issue [#8](https://github.com/0xFE1C/AXION/issues/8) (Transcript UI virtualization — resolved in M0-06).
  - **Open for M1+ (6):** Issue [#1](https://github.com/0xFE1C/AXION/issues/1) (MCP client — M3/F007), Issue [#2](https://github.com/0xFE1C/AXION/issues/2) (Codegraph — M7/F018), Issue [#3](https://github.com/0xFE1C/AXION/issues/3) (Browser — M5/F011), Issue [#4](https://github.com/0xFE1C/AXION/issues/4) (Android — M6/F012), Issue [#5](https://github.com/0xFE1C/AXION/issues/5) (iOS — M6/F012), Issue [#6](https://github.com/0xFE1C/AXION/issues/6) (Safety kill switch — M4/F008).

### 2.5 Spikes S-01, S-07, S-08 Attached (Exit Criterion #5) — **PASS**

- **S-01 (10k-row Slint `ListView` virtualization):** 8 initial mounted delegates of 10,000 rows; 240 scroll frames **avg 0.85 ms (1170.1 fps, p95 0.93 ms, max 1.05 ms, 0 dropped frames)**; `ensure-row-visible` **0-row max error**; 60 Hz batch **0.80 ms/tick**; RSS **9.33 → 16.47 MB** (spike release) and **+62.4 MB delta / 86.1 MB total** (production `AppWindow` debug test). Full report: [`S-01.md`](../plan/spikes/S-01.md).
- **S-07 (`redb` crash recovery & 100k search):** 10/10 storage tests passing across 3 OSes; results summarized in §2.3 above. Full report: [`S-07.md`](../plan/spikes/S-07.md).
- **S-08 (Provider fixtures & SSE fuzzing):** Token-free recorded fixtures for Chat Completions, Responses, Messages, and Gemini pass deterministically across chunk splits `[1, 2, 3, 7, 19, 64, 4096]` and LF/CRLF; **3,000 mutated inputs × 4 parsers = 12,000 evaluations (8,269 SSE frames), 0 panics**; malformed/unmappable events surface `ProviderError::ProtocolMismatch` preserving raw payloads. **Note:** Fixture-only verification; no live provider claim is made until S-09. Full report: [`S-08.md`](../plan/spikes/S-08.md).

### 2.6 Architectural & Licensing Compliance (M0-09, M0-10) — **PASS**

- **ADR-0002 Stage 1 (`M0-09`):** `cargo tree -p axion-core --edges normal` now contains strictly `serde` and `thiserror` (zero `slint`, `redb`, `tokio`, `reqwest`, or adapter crates). `axion-ui` depends strictly on `axion-core`, `slint`, and `image` (and validates all 12 bundled gettext catalogs independently). `axion-app` now enables `[lints] workspace = true`. Enforced in CI by the `core-boundary` job.
- **ADR-0001 Option B (`M0-10`):** Official `AboutSlint` widget renders in `ui/SplashWindow.slint` (visually verified in [`m0-10-splash-about-slint.png`](evidence/m0-10-splash-about-slint.png)), verbatim Slint Royalty-free 2.0 text and 654-package license summary ship in [`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md), and `cargo deny check` passes in CI.

---

## 3. Decisions Made & Assumptions Updated

- **ADR-0001 (Option B, Apache-2.0 + Slint Royalty-free 2.0):** Executed in `M0-02` (`deny.toml`) and `M0-10` (`AboutSlint` in `SplashWindow.slint` + `THIRD_PARTY_NOTICES.md`). Note: per Constitution Article VIII, recording the license addendum inside `.specs/constitution.md` is deferred for explicit owner sign-off (Open Question #1 below).
- **ADR-0002 (Crate Layout — Stage 1):** Executed in `M0-09`; transitional `crates/axion-services` isolates adapter-coupled orchestration so `axion-core` is strictly pure without a big-bang rewrite. Stage 1 record appended to [`ADR-0002-crate-layout.md`](../decisions/ADR-0002-crate-layout.md).
- **ADR-0026 (Permanent removal of L6/L7):** Strictly respected — zero cookie, `localStorage`, `storageState`, shim, or browser-transport code exists or was added.
- **Assumptions updated:**
  - `A-011` marked `resolved (M0-11)` in [`.specs/assumptions.md`](../assumptions.md) after fixing all 13 legacy broken links (`validate_specs.py` 0 warnings).
  - `A-037` hardware note: local spike runs executed on a 6-core / 12-thread CPU with 15 GiB RAM (slightly below the 8-core / 16 GB reference target, making all measured timings conservative).

---

## 4. Risks and Unknowns

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Live provider verification deferred until S-09** | Fixture replay proves parser correctness but not live vendor wire drift or OAuth/keychain UX. | Schedule S-09 in M3 with explicit owner-provided test credentials/consent. | Engineering |
| **Linux/macOS/Windows OS keychain backend behavior (`A-017`)** | Headless Linux (no `org.freedesktop.secrets` daemon) may fail without file-vault fallback. | Validate real OS keychain + encrypted fallback during M1 (`001`/`003`/`005`). | Security |
| **Muted metadata caption contrast (`3.68:1 – 4.26:1` in 6 non-default themes)** | Passes WCAG AA large/UI (`3.0:1`), below `4.5:1` strict normal body text if used for small captions. | Optionally lighten/darken `text-muted` in those 6 palettes during M1 polish. | Design / UI |
| **7 transitive `unmaintained` RustSec warnings** | Zero known CVEs or unsoundness, but `bincode 2.0.1`, `chrono`, `ttf-parser`, `zbus` sub-crates are flagged unmaintained upstream (pulled via Slint/keyring). | Monitor upstream Slint & keyring releases; keep `cargo-audit` active in CI. | Engineering |
| **GitHub Actions Node 20 deprecation notice** | `actions/checkout@v4` and `actions/upload-artifact@v4` emit a runner warning (auto-run on Node 24). | Bump to `@v5` / Node 24-native action releases in a routine M1 chore. | Engineering |

---

## 5. Blocked Capabilities

No M0 exit criterion is blocked. Two local-only tooling deltas were mitigated cleanly via GitHub Actions CI:

```
Blocked: Local `cargo-deny` and `rustup` execution on the Arch Linux developer host
Tried: Local PATH inspection (`which cargo-deny rustup`); system Arch Linux `rust 1:1.100.0-1` package provides `rustc`/`cargo`/`rustfmt`/`clippy` without `rustup` or `cargo-deny` installed.
Result: `cargo deny check` could not be invoked locally without installing external binaries outside the repo.
Ships instead: `cargo-deny` runs on every push/PR in GitHub Actions CI (`taiki-e/install-action@cargo-deny`, verified green on Job 142454140894 in Run 46592166899); `rust-toolchain.toml` pins `1.100.0` for all `rustup`-managed environments and CI runners.
User loses: Nothing in CI or release verification; local developers on Arch without `cargo-deny` rely on CI unless they install `cargo-deny`.
Issue: Non-blocking; tracked as developer ergonomics note (install `cargo-deny` optionally via distro or `cargo install`).
```

---

## 6. Open Questions for the Product Owner

1. **Constitution ADR-0001 addendum (Article VIII):** May we append the ratified ADR-0001 Option B license & `AboutSlint` attribution addendum (`ui/SplashWindow.slint` + `THIRD_PARTY_NOTICES.md`) to `.specs/constitution.md` as the first housekeeping commit of M1?
   - **Recommended default:** Yes — keeps `.specs/constitution.md` synchronized with ratified ADR-0001.
2. **Muted text contrast (`text-muted`) in 6 curated themes:** Should we bump `text-muted` in `NordFrost`, `AuroraViolet`, `EmeraldTerminal`, `EmberDusk`, `PaperSand`, and `SakuraRose` from `3.68–4.26:1` up to `>= 4.5:1` so even secondary metadata captions meet strict normal-text WCAG AA?
   - **Recommended default:** Yes — small token tweak in M1 (`001-desktop-shell`) while keeping each theme's visual identity intact.
3. **M1 authorization (G5 Sign-off):** Do you approve exiting **M0 (Foundations)** and starting **M1 — Shell, Onboarding, and Storage** (`001-desktop-shell`, `002-onboarding`, `003-local-storage`)?
   - **Recommended default:** Approve G5 (M0) and authorize M1.

---

## 7. Proposed Next Phase

- **Next milestone:** **M1 — Shell, Onboarding, and Storage** (per [`.specs/plan/milestones.md`](../plan/milestones.md) and [`.specs/plan/delivery-plan.md`](../plan/delivery-plan.md)):
  - Feature `001-desktop-shell`: finish remaining desktop shell ACs (navigation, layout persistence, accessibility, keyboard focus, command palette).
  - Feature `002-onboarding`: complete 5-step onboarding with local Ollama auto-detection, workspace picker, and resumable state.
  - Feature `003-local-storage`: wire the M0-07 hardened `AxionStore` backup/quarantine/search/export capabilities end-to-end into the UI and event projections.
- **Estimated effort:** 1–2 focused engineering sessions once G5 written approval is received.
