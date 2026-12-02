# Plan - Feature 017 - Scientific writing

Status: **Authoritative (M9 Implementation)** · Last updated: 2026-12-02
Milestone: M9 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADR: [ADR-0015](../../decisions/ADR-0015-latex-typst-strategy.md)

## 1. Summary and approach

`axion-runtime-office` implements reproducible, offline-first scientific writing (`crates/axion-runtime-office/src/scientific.rs`) supporting **Typst** project compilation with live RGBA preview + PDF emission, real **BibTeX / BibLaTeX** parsing (`biblatex 0.12`, official Typst organization crate, `MIT OR Apache-2.0`) with deterministic **CSL** citation & bibliography formatting (IEEE, APA, Chicago, ACM, plus custom `.csl` XML parsed via patched `quick-xml 0.42`), vector/raster figure generation, actionable reference linting, reproducible submission templates, managed offline **LaTeX** compilation (`Tectonic` with network downloads disabled + `--no-shell-escape`, or system `pdflatex`/`xelatex`), and a transparent **LaTeX-to-Typst conversion helper** that preserves the original `.tex` side-by-side and documents every unsupported construct (`REQ-017-02` §8).

### Supply-chain security note (audited 2026-12-02)

In-process `typst 0.15.1` and `hayagriva 0.10.1` both transitively depend on `citationberg 0.7.0 -> quick-xml 0.38.4`, which carries two active HIGH (`7.5`) RustSec DoS vulnerabilities (`RUSTSEC-2026-0194`, `RUSTSEC-2026-0195`, fixed in `quick-xml >= 0.41.0`) with no patched `citationberg` release yet. Per Constitution Article VI (`cargo audit` & `cargo deny check` zero vulnerabilities), AXION does not suppress those CVEs:
- Citations parse real `.bib` files through official **`biblatex 0.12`** (zero `quick-xml 0.38.4` dependency) + pure-Rust CSL formatter (`quick-xml 0.42`).
- Typst compilation sits cleanly behind the `TypstCompiler` trait with **two implementations**: `ExternalTypstCliCompiler` (invokes user/managed `typst compile` offline via `tokio::process::Command`) and `NativeTypstPaperCompiler` (100% pure-Rust offline Typst parser, citation resolver, SVG/chart figure renderer, reference linter, incremental cache, real `lopdf 0.47` multi-page PDF emitter, and RGBA page preview renderer). Once `citationberg` releases on `quick-xml >= 0.41`, in-process `typst` drops cleanly behind the same `TypstCompiler` trait with zero API breakage.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Reproducible papers with citations, figures, templates, linting, live preview, and zero-dead-end LaTeX -> Typst fallback. |
| II Architecture | PASS | Four explicit traits (`TypstCompiler`, `LatexCompiler`, `CitationResolver`, `ConversionHelper`) with preferred + boring fallback implementations. |
| III Security | PASS | `--no-shell-escape` enforced on all LaTeX invocations; `\write18` rejected at lint/pre-compile; untrusted `.bib`/`.tex`/`.typ` metadata tagged `"untrusted_data": true`. |
| IV Connectivity | PASS | Strictly offline after setup (`NFR-017-04`); Tectonic auto-downloads explicitly disabled (`--only-cached` / offline bundle verification). |
| V Quality | PASS | `TST-017-01..03` verify full paper compilation + live UI preview (`AC-017-01`), missing-TeX Typst fallback with documented loss (`AC-017-02`), and a **50-citation `.bib` + CSL** paper fixture (`AC-017-03`). |
| VI Supply chain | PASS | Uses `biblatex 0.12`, `lopdf 0.47`, `quick-xml 0.42`, `image` (`MIT`/`Apache-2.0`, 0 CVEs); Pandoc (`GPL-2.0-or-later`) is never linked. |
| VII UX | PASS | Compiled paper preview & citation/lint summary render directly in Workbench `Tab 7: Artifacts & Document Visual Critique` (`m9-documents-science-workbench.png`). |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> tests -> ledger -> G5 gate obeyed. |

## 3. Architecture and components

Implemented in `crates/axion-runtime-office/src/scientific.rs` and wired into `crates/axion-app/tests/documents_science_m9_e2e_ui.rs`:

- **`CitationResolver` trait & `BiblatexCslResolver`:**
  - Parses real BibTeX / BibLaTeX `.bib` files via `biblatex::Bibliography::parse`.
  - Formats in-text citations and bibliography entries per `CslStyle` (`Ieee`, `Apa`, `Chicago`, `Acm`, or `CustomXml` parsed via `quick-xml 0.42`), including deterministic ordering, author-year / numeric labels, `et al.` formatting, year/venue/DOI rendering, and zero-loss resolution for 50+ citations (`AC-017-03`).
- **`ReferenceLinter` (`NFR-017-02`):**
  - Reports actionable diagnostics with file, 1-based line number, severity, and suggested fix: unresolved citations (with Levenshtein closest-key suggestion), unused `.bib` entries, missing figure labels, duplicate labels, missing font fallback warnings, and forbidden `\write18` shell-escape attempts.
- **`SubmissionTemplate` (`NFR-017-03`):**
  - Reproducible, deterministic offline templates: `IeeeConference`, `AcmSigconf`, `ArxivPreprint`, `NeuripsPaper`.
- **`FigureGenerator`:**
  - Generates deterministic vector SVG + rasterized RGBA figures (e.g., bar/line benchmark figures from structured series data) embedded into both PDF and live preview pages.
- **`TypstCompiler` trait (`ExternalTypstCliCompiler` + `NativeTypstPaperCompiler`):**
  - Incremental compile cache keyed by BLAKE3 hash of `(source, bib, csl_style, figures)` (`NFR-017-01`, reporting `cache_hit: bool` and `rebuilt_stages`).
  - Emits real multi-page `lopdf 0.47` PDF bytes + crisp RGBA preview PNG bytes matching the compiled PDF.
- **`LatexCompiler` trait (`ManagedLatexCompiler`):**
  - Detects managed offline `Tectonic` bundle or system `pdflatex`/`xelatex`; enforces `allow_network = false` (`NFR-017-04`) and `shell_escape = false` (§7); returns `LatexAvailability::Unavailable` cleanly when absent.
- **`ConversionHelper` trait (`LatexToTypstConverter`):**
  - Converts LaTeX papers (`\title`, `\author`, `\section`, `\subsection`, `\cite{}`, `\ref{}`, `\label{}`, `\begin{figure}`, `\includegraphics`, `\caption`, `\bibliography`, `\bibliographystyle`, `\textbf`, `\emph`, inline/display math) to compilable Typst.
  - Preserves original `.tex` untouched side-by-side (`original_tex_path` + `converted_typst_path`) and returns a structured `ConversionLossReport` listing every untranslated construct (`\begin{tikzpicture}`, `\usetikzlibrary`, `\def`, `\newcommand`, custom packages, blocked `\write18`) with line numbers and mitigation (`REQ-017-02` §8, `AC-017-02`).

## 4. Data model and storage

- `ScientificProject`, `PaperTemplate`, `FigureSpec`, `CitationEntry`, `FormattedBibliography`, `LintDiagnostic`, `CompileResult` (with `pdf_path`, `preview_png_path`, `resolved_citations`, `bibliography`, `lint_diagnostics`, `incremental_cache_hit`, `offline_verified`), and `ConversionOutcome` (with `original_tex_preserved`, `typst_source`, `loss_items`).

## 5. Contracts

- `CitationResolver::resolve_bibliography(&self, bib_src: &str, cited_keys: &[String], style: &CslStyle) -> Result<FormattedBibliography, OfficeError>`
- `TypstCompiler::compile(&self, project: &ScientificProject, cache: &mut IncrementalCompileCache) -> Result<CompileResult, OfficeError>`
- `LatexCompiler::compile_or_fallback(&self, latex_project: &LatexProject, typst: &dyn TypstCompiler, converter: &dyn ConversionHelper, cache: &mut IncrementalCompileCache) -> Result<LatexCompileOutcome, OfficeError>`
- `ConversionHelper::convert_latex_to_typst(&self, latex_source: &str) -> ConversionOutcome`

## 6. Key decisions (ADR links)

- [ADR-0001 License](../../decisions/ADR-0001-license.md)
- [ADR-0014 Document engines](../../decisions/ADR-0014-document-engines.md)
- [ADR-0015 LaTeX strategy and Typst fallback](../../decisions/ADR-0015-latex-typst-strategy.md)

## 7. Test strategy

- `TST-017-01` (`AC-017-01`): `crates/axion-app/tests/documents_science_m9_e2e_ui.rs::tst_017_01_compiled_paper_and_office_workbench_demo` (compiles Typst paper with citations, generated figure, linting, reproducible template, plus XLSX/PPTX/PDF artifacts, renders live Workbench Tab 7 preview PNG `.specs/quality/evidence/m9/m9-documents-science-workbench.png`)
- `TST-017-02` (`AC-017-02`): `crates/axion-runtime-office/tests/scientific_m9_acceptance.rs::tst_017_02_missing_tex_falls_back_to_typst_preserving_source_and_documenting_loss`
- `TST-017-03` (`AC-017-03`): `crates/axion-runtime-office/tests/scientific_m9_acceptance.rs::tst_017_03_fifty_citation_paper_resolves_all_and_matches_csl`

## 8. Fallback implementations and degradation behavior

- **Missing/blocked TeX distribution (`REQ-017-01` §8):** Automatically falls back to `TypstCompiler` via `LatexToTypstConverter` with zero dead ends.
- **Construct loss during conversion (`REQ-017-02` §8):** Original `.tex` source is kept untouched side-by-side alongside `.typ` output, and every dropped/degraded construct is reported in `ConversionLossReport`.
- **External `typst` binary unavailable:** Uses `NativeTypstPaperCompiler` offline in-process with identical PDF + PNG preview output contract.

## 9. Security and threat notes

- Shell-escape (`--shell-escape` / `\write18`) is unconditionally disabled and flagged as a critical lint error.
- Network access during compile is forbidden (`NFR-017-04`); Tectonic auto-downloads are disabled.
- All parsed BibTeX/LaTeX/Typst metadata returned to agents is marked `"untrusted_data": true`.

## 10. Rollout, migration, rollback

Purely additive module (`crates/axion-runtime-office/src/scientific.rs`) and non-breaking `Tab 7` preview image slot in `ui/WorkbenchView.slint`.

## 11. Risks and mitigations

- **Upstream `citationberg 0.7.0` / `typst 0.15.1` `quick-xml 0.38.4` CVEs:** Documented with blocked-report block; trait boundary allows one-line adapter upgrade as soon as upstream patches `citationberg`.
- **Missing system fonts on minimal Linux/CI runners:** `NativeTypstPaperCompiler` uses deterministic built-in PDF Type1 standard fonts (`Helvetica`, `Times-Roman`, `Courier`) + crisp bitmap glyph rendering for PNG preview so layout never fails on fontless CI hosts while surfacing explicit missing-font warnings when requested custom fonts are absent.

## 12. Research references

- [R11 Documents and Science](../../research/findings/R11-documents-science.md)
- [ADR-0015](../../decisions/ADR-0015-latex-typst-strategy.md)
