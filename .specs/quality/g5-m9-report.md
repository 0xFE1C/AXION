# Gate G5 (M9 Documents and Science) Report — 2026-12-02

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M9 — Documents and science (`016-office-documents`, `017-scientific-writing`)**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46804937136`](https://github.com/0xFE1C/AXION/actions/runs/46804937136) (`df97b2170fa6fc114ab3ce4cbb783920a8d54eb6`, **9/9 jobs green on the first attempt across Linux, Windows, and macOS**)

> **Gate rule:** No M10 (`018-code-intelligence`, `019-voice-input` — bounded 3-layer tree-sitter/LSP CPG closing the last remaining baseline R00 GitHub Issue `#2`, and local-first push-to-talk dictation with Indonesian auto-detect) production feature work starts until the product owner provides written approval of this G5 M9 report.

---

## 1. What Was Completed

All **10 M9 tasks** (`TASK-016-01`..`05`, `TASK-017-01`..`05`) covering **4 requirements** (`REQ-016-01`..`02`, `REQ-017-01`..`02`), **8 NFRs** (`NFR-016-01`..`04`, `NFR-017-01`..`04`), and **6 acceptance criteria** (`AC-016-01`..`03`, `AC-017-01`..`03`) are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json) (**114/134** cumulative ACs passing across M0–M9), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl). All added crates (`rust_xlsxwriter 0.105`, `calamine 0.39`, `lopdf 0.47`, `zip 9.9`, `quick-xml 0.42`, `biblatex 0.12`) are permissive `MIT` / `Apache-2.0` with **0 RustSec vulnerabilities** and **0 `cargo-deny` license mismatches**; `THIRD_PARTY_NOTICES.md` and the runtime license registry are updated (`NFR-016-04`).

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **Feature `016` — Office & Documents** (`TASK-016-01`..`05`) | Authored normative [`016-office-documents/plan.md`](../features/016-office-documents/plan.md) aligning `ADR-0014`; built `crates/axion-runtime-office/src/documents.rs`: real `.xlsx` creation (`rust_xlsxwriter 0.105` with styled headers, `=SUM`/`=AVERAGE` formulas, native Excel charts) + independent `calamine 0.39` read-back; surgical byte-preserving OOXML editing (`zip 9.9` + `quick-xml 0.42`) across `.xlsx`, `.docx`, and template-cloned `.pptx` proving unmodified styles, themes, slide masters, charts, and inert macros remain BLAKE3 byte-identical (`ByteStabilityReport`); real `.pdf` create, AcroForm fill, multi-PDF merge, bounded-memory text extraction, and encrypted-PDF fail-closed protection (`lopdf 0.47`); `DocumentPreviewRenderer` (`ExternalLibreOfficeRenderer` + offline `NativeRustPreviewRenderer` reading saved bytes `NFR-016-02`), `OcrBackend` (`ExternalOcrBackend` + `TextLayerExtractFallback`), `MemoryBudgetGuard` (`NFR-016-03`), `PermissionPolicy` gating, `untrusted_data: true` tagging, §8 read-only fidelity-loss & source-preserving round-trip fallbacks, and updated `THIRD_PARTY_NOTICES.md` (`NFR-016-04`) | `e56aaa4`, `df97b21` | [`f016_017-documents-science.log`](evidence/m9/f016_017-documents-science.log) | DONE |
| **Feature `017` — Scientific Writing** (`TASK-017-01`..`05`) | Authored normative [`017-scientific-writing/plan.md`](../features/017-scientific-writing/plan.md) aligning `ADR-0015`; built `crates/axion-runtime-office/src/scientific.rs`: official Typst `biblatex 0.12` BibTeX/BibLaTeX parser + deterministic CSL formatter (`IEEE`, `APA`, `Chicago`, `ACM`, plus custom `.csl` XML parsed safely via patched `quick-xml 0.42`, verified on a **50-citation** paper); deterministic SVG + PNG scientific figure generator; actionable reference linter (`NFR-017-02`, closest-key Levenshtein suggestions, missing-font warnings, unconditional `\write18` shell-escape rejection); reproducible offline templates (`IEEE`, `ACM`, `arXiv`, `NeurIPS`); `TypstCompiler` (`ExternalTypstCliCompiler` + offline `NativeTypstPaperCompiler` with BLAKE3 incremental compile cache, real multi-page `lopdf` PDF output, and crisp live preview PNG); `ManagedLatexCompiler` (`--only-cached` offline Tectonic / `-no-shell-escape` system TeX) + `LatexToTypstConverter` fallback keeping original `.tex` untouched side-by-side and documenting every lost construct (`REQ-017-02` §8) | `e56aaa4`, `df97b21` | [`f016_017-documents-science.log`](evidence/m9/f016_017-documents-science.log), [`m9-documents-science-workbench.png`](evidence/m9/m9-documents-science-workbench.png) | DONE |
| **Workbench UI Live Preview, Tool Registry & G5 Report** | Enabled `document_generate` (`available: true`) in `crates/axion-services/src/tools.rs`; wired live saved-artifact preview frame (`wb-has-artifact-preview`, `wb-artifact-preview-caption`, `wb-dock-artifacts-list`, `wb-document-critique-summary`) into Workbench `Tab 7: Artifacts & Document Visual Critique` (`ui/WorkbenchView.slint`, `ui/app.slint`); visually verified [`m9-documents-science-workbench.png`](evidence/m9/m9-documents-science-workbench.png); fresh debug build (`target/debug/axion-app`, `690M`), full local suite (**160/160 passed**), 3-OS CI (**9/9 green** on first attempt), and this G5 Gate Report | *(this commit)* | [`m9-local-demo.log`](evidence/m9/m9-local-demo.log), [`m9-final-ci.json`](evidence/m9/m9-final-ci.json), [`m9-documents-science-workbench.png`](evidence/m9/m9-documents-science-workbench.png) | DONE |

---

## 2. M9 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green, first attempt)**

Verified on GitHub Actions run [`46804937136`](https://github.com/0xFE1C/AXION/actions/runs/46804937136) (`df97b2170fa6fc114ab3ce4cbb783920a8d54eb6`, full JSON record in [`m9-final-ci.json`](evidence/m9/m9-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** (`14s`) | [Job `143200449546`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449546) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** (`5s`) | [Job `143200449774`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449774) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** (`22s`) | [Job `143200449171`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449171) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** (`3m12s`) | [Job `143200449514`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449514) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** (`27s`) | [Job `143200449683`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449683) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** (`20s`) | [Job `143200449518`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449518) |
| Test (`linux`) | `ubuntu-latest` | **PASS** (`6m41s`) | [Job `143200449603`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449603) |
| Test (`windows`) | `windows-latest` | **PASS** (`14m23s`) | [Job `143200449587`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449587) |
| Test (`macos`) | `macos-latest` | **PASS** (`10m37s`) | [Job `143200449645`](https://github.com/0xFE1C/AXION/actions/runs/46804937136/job/143200449645) |

**Local M9 final fresh verification on `df97b21`** ([`m9-local-demo.log`](evidence/m9/m9-local-demo.log), host: Arch Linux x86_64, 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`690M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `image`, `slint`.
- Per-crate workspace tests across all 11 crates: **160 passed, 0 failed, 0 ignored** across 81 test binaries (up from 154 in M8, 144 in M7, 138 in M6, 129 in M5, 120 in M4, 113 in M3, 79 in M2, 64 in M1, 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: **0 vulnerabilities**, 0 unsound advisories (8 allowed transitive `unmaintained` warnings across 710 resolved crates).

### 2.2 M9 Exit Criteria Verification (`milestones.md`) — **PASS**

Exit criterion: *"Agent produces XLSX, PPTX, PDF, and a compiled paper with citations"* (all 6 Feature `016`/`017` ACs verified in [`f016_017-documents-science.log`](evidence/m9/f016_017-documents-science.log) and [`m9-local-demo.log`](evidence/m9/m9-local-demo.log)):

1. **`TST-016-01` (`AC-016-01`, `REQ-016-01`, `NFR-016-01..03`):** Enforces `PermissionPolicy` (`ReadOnly` denied; `WorkspaceWrite` allowed), surgically edits a paragraph in a styled DOCX containing theme, chart, external link, and inert `vbaProject.bin`, verifies every unmodified part is **BLAKE3 byte-identical**, confirms live preview rendered from saved bytes (`preview.saved_file_blake3 == hash(saved_file)`) shows the edit and surfaces macro/external-link notices, exercises `REQ-016-01` §8 read-only preview + fidelity-loss label fallback without altering source, rejects encrypted PDFs fail-closed (`AXION_ERR_OFFICE_ENCRYPTED_PDF`), and enforces `MemoryBudgetGuard` (`AXION_ERR_OFFICE_MEMORY_BUDGET`).
2. **`TST-016-02` (`AC-016-02`, `REQ-016-02`, `NFR-016-04`):** Round-trips generated XLSX (`=SUM`, `=AVERAGE`, chart) via independent `calamine 0.39`; creates, fills AcroForm fields, merges 2 PDFs, extracts text, and tests OCR text-layer fallback via `lopdf 0.47`; verifies `REQ-016-02` §8 round-trip failure keeps original source untouched with fixture issue summary; verifies `bundled_tool_license_registry()` records every crate/CLI tool with SPDX license + accepted ADR and confirms `Pandoc` is never statically linked.
3. **`TST-016-03` (`AC-016-03`, `REQ-016-01`, `REQ-016-02`):** Edits styled XLSX template with native line chart (`xl/styles.xml` + `xl/charts/chart*.xml` byte-identical, formula preserved on `calamine` reopen) and clones/edits styled PPTX executive deck template (`ppt/theme/theme1.xml` + `ppt/charts/chart1.xml` + `ppt/slides/slide2.xml` byte-identical, updated text verified on reopen).
4. **`TST-017-01` (`AC-017-01`, [`m9-documents-science-workbench.png`](evidence/m9/m9-documents-science-workbench.png)):** End-to-end M9 exit demo: confirms `document_generate` enabled in `NativeToolRegistry`; produces verified `q4_metrics.xlsx` (`=SUM` DAG indexed into `redb` + `calamine` round-trip), `board_deck.pptx` (template-clone), `compliance_packet.pdf` (AcroForm filled + `lopdf` round-trip), and compiles reproducible IEEE Conference Typst paper `axion_paper.pdf` with 3 resolved BibTeX/CSL citations, generated SVG/PNG benchmark figure, 0 lint errors, and `INV-019` visual critique pass; renders **Workbench `Tab 7: Artifacts & Document Visual Critique`** displaying the crisp compiled paper preview PNG + all 4 artifacts (visually verified sharp with zero clipping).
5. **`TST-017-02` (`AC-017-02`, `REQ-017-02`, `NFR-017-04`):** Verifies offline Tectonic (`--only-cached --bundle`) and system TeX (`-no-shell-escape`) argv builders; simulates missing/blocked TeX distribution on a `.tex` paper containing `\usetikzlibrary`, `\begin{tikzpicture}`, and `\newcommand`; confirms transparent Typst fallback compiles a readable PDF + preview, preserves original `.tex` **BLAKE3 byte-identical side-by-side**, writes `.converted.typ`, documents all 3 lost constructs with line numbers and mitigations, and flags `\write18` as critical `SCI-SEC-001`.
6. **`TST-017-03` (`AC-017-03`, `REQ-017-01`, `NFR-017-01..04`):** Compiles a **50-citation** paper (`ref01`..`ref50`) via `biblatex 0.12` + CSL across `IEEE` (`[1]`..`[50]` in appearance order), `APA` (alphabetical surname sorting + `et al.` + `https://doi.org/`), and `CustomCslXml` (`quick-xml 0.42`); verifies all 50/50 citations resolve across multi-page `lopdf` PDF output, verifies BLAKE3 incremental compile cache hit on unchanged recompile, and verifies actionable typo/missing-font lint diagnostics.

---

## 3. Risks, Unknowns & Blocked Capabilities

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Upstream `citationberg 0.7.0` / `typst 0.15.1` pinning vulnerable `quick-xml 0.38.4`** | Prevents statically linking in-process `typst 0.15.1` / `hayagriva 0.10.1` without violating `cargo audit` / `cargo deny` (2 HIGH DoS CVEs). | Isolated behind `TypstCompiler` & `CitationResolver` traits; `biblatex 0.12` + pure-Rust CSL (`quick-xml 0.42`) + `ExternalTypstCliCompiler` + `NativeTypstPaperCompiler` ship with 0 CVEs and drop-in upgrade path once upstream bumps `quick-xml >= 0.41`. | Engineering |
| **Upstream `docx-rs 0.4.22` pinning vulnerable `zip 8.6.0`** | Pulling `docx-rs` introduces 8 active RustSec CVEs (`RUSTSEC-2026-0367..0548`). | Excluded per Constitution Article VI; native OOXML `.docx` creator, surgical byte-preserving editor, and structural XML/rels validator ship directly on patched `zip 9.9` + `quick-xml 0.42`. | Engineering |

```
Blocked: Statically linking `docx-rs 0.4.22` for DOCX handling
Tried: Resolved `docx-rs 0.4.22` in `crates/axion-runtime-office/Cargo.toml` and ran `cargo audit` + `cargo tree -i zip@8.6.0`.
Result: `docx-rs 0.4.22` pulls `zip 8.6.0` carrying 8 active critical/high RustSec CVEs (`RUSTSEC-2026-0367`, `0368`, `0369`, `0429`, `0545`, `0546`, `0547`, `0548`, patched in `zip >= 9.0.5`), failing `cargo audit` and `cargo deny`.
Ships instead: Pure-Rust ISO/IEC 29500 OOXML `.docx` creator, surgical byte-preserving editor (keeping styles, theme, charts, and inert macros BLAKE3 byte-identical), and XML/relationship round-trip validator directly over patched `zip 9.9` + `quick-xml 0.42`.
User loses: Complex docx-rs builder sugar for niche OOXML elements (e.g. tracked changes); all M9 ACs pass with stronger byte-stability guarantees and 0 CVEs.
Issue: Tracked in `.specs/features/016-office-documents/plan.md` §11 (re-evaluate once `docx-rs` upgrades to `zip >= 9.0.5`).
```

```
Blocked: Statically linking in-process `typst 0.15.1` / `hayagriva 0.10.1` crates
Tried: Resolved `typst 0.15.1`, `typst-pdf 0.15.1`, `typst-render 0.15.1`, `hayagriva 0.10.1`, `citationberg 0.7.0` and audited via `cargo audit` + `cargo tree -i quick-xml@0.38.4`.
Result: `citationberg 0.7.0` (required by both `hayagriva 0.10.1` and `typst-library 0.15.1`) pins `quick-xml 0.38.4` carrying 2 HIGH (7.5) DoS CVEs (`RUSTSEC-2026-0194`, `RUSTSEC-2026-0195`, fixed in `quick-xml >= 0.41.0`), failing `cargo audit` and `cargo deny`.
Ships instead: Official Typst `biblatex 0.12` parser + pure-Rust CSL engine (`quick-xml 0.42`, IEEE/APA/Chicago/ACM/custom `.csl` XML) + `ExternalTypstCliCompiler` (preferred when `typst` CLI is installed) + offline `NativeTypstPaperCompiler` (`lopdf 0.47` multi-page PDF + RGBA preview + SVG/PNG figures + incremental cache) behind the `TypstCompiler` trait with 0 CVEs.
User loses: Full Typst scripting/math layout macros in-process when external `typst` CLI is not installed; installing the official `typst` CLI activates full layout via `ExternalTypstCliCompiler`, and in-process `typst` drops straight behind the trait once `citationberg` upgrades `quick-xml`.
Issue: Tracked in `.specs/features/017-scientific-writing/plan.md` §1 & §11.
```

```
Blocked: Local `cargo-deny` execution on the Arch Linux developer host
Tried: Local PATH check (`command -v cargo-deny`); Arch system Rust package omits `cargo-deny`.
Result: `cargo deny check` runs in GitHub Actions CI rather than locally.
Ships instead: `cargo-deny` runs on every push/PR in CI and passed cleanly (Job 143200449683 in Run 46804937136).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

---

## 4. Open Questions for the Product Owner

1. **Gate G5 (M9) Sign-off & M10 Authorization:** Do you approve exiting **M9 — Documents and science** and starting **M10 — Intelligence and voice** ([`018-code-intelligence`](../features/018-code-intelligence/spec.md) — closing the **last remaining open baseline R00 GitHub Issue [#2](https://github.com/0xFE1C/AXION/issues/2)** — and [`019-voice-input`](../features/019-voice-input/spec.md) — 10 tasks, 3 requirements, 5 ACs: bounded 3-layer tree-sitter/LSP CPG with `< 1s` incremental updates & 1M-line scale budget + local-first push-to-talk dictation with Indonesian auto-detect, always-visible recording indicator, explicit mic permission, and zero audio upload by default)?
   - **Recommended default:** Approve G5 (M9) and authorize M10.
2. **M10 Codegraph & Local-First Voice Architecture (`ADR-0016` & `REQ-019-01`):** Should M10:
   - Fix all `R00/R12` defects in `axion-codegraph` (eliminate bare-name call-edge broadcasting, delete stale edges on file reindex/delete, add a revision column, implement the bounded 3-layer CPG: `contains/declares`, lexical+LSP `calls/imports` with explicit `calls_unresolved`, and intraprocedural def-use, managed LSP consent & stdio JSON-RPC adapter with tree-sitter fallback, corruption recovery, and `< 1s` incremental + 1M-line benchmark fixtures) and **close GitHub Issue `#2`** (making **8 of 8** baseline R00 issues closed); AND
   - Implement `Feature 019` voice input behind clean traits (`AudioCapturePort` + `SpeechToTextEngine` with local-first Whisper/sherpa CLI/model adapter + deterministic offline test/PCM engine + explicit-consent cloud STT opt-in, Indonesian + English language auto-detect, always-visible live recording indicator in the Workbench composer, and a strict zero-network-audio audit test `AC-019-02`) without introducing heavy native C++/ONNX build breaks across Linux/Windows/macOS CI?
   - **Recommended default:** Yes — real `axion-codegraph` CPG + stdio LSP + 1M-line fixture closing Issue `#2`, and zero-CVE local-first voice pipeline + live composer recording indicator + zero-network audit verified across 3-OS CI.

---

## 5. Proposed Next Phase

- **Next milestone:** **M10 — Intelligence and voice** (per [`.specs/plan/milestones.md`](../plan/milestones.md), exit criterion: *"Symbol/call-graph queries within budget; local dictation works"*):
  - **Feature `018-code-intelligence` (`TASK-018-01`..`05`, `AC-018-01`..`03`, closes Issue `#2`):** Bounded 3-layer CPG (`ADR-0016`) over tree-sitter (`Rust`, `TypeScript`, `Python`, `Go`) + consent-gated stdio LSP manager with tree-sitter fallback, stale-edge deletion & revision tracking, index corruption recovery, `< 1s` incremental single-file reindex, and 1M-line query/index scale fixture.
  - **Feature `019-voice-input` (`TASK-019-01`..`05`, `AC-019-01`..`02`):** Local-first push-to-talk & dictation pipeline with explicit microphone permission, Indonesian language auto-detect, always-visible recording indicator wired into the Workbench composer (`composer-voice-available = true`), strict zero-audio-upload-by-default network audit (`AC-019-02`), and explicit-consent cloud opt-in / text fallback when local STT or microphone is unavailable (`REQ-019-01` §8).
