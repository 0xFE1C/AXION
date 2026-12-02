# Plan - Feature 016 - Office and documents

Status: **Authoritative (M9 Implementation)** · Last updated: 2026-12-02
Milestone: M9 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADR: [ADR-0014](../../decisions/ADR-0014-document-engines.md)

## 1. Summary and approach

`axion-runtime-office` implements real native-Rust document creation, surgical byte-preserving in-place editing, live preview generation, and independent reference-library round-trip validation across all four target formats (**XLSX**, **DOCX**, **PPTX**, **PDF**) while strictly upholding `ADR-0014`, `ADR-0001`, Constitution Article VI (`cargo deny` / `cargo audit` zero vulnerabilities), and Article III (`untrusted_data` tagging + `PermissionPolicy` enforcement).

### Verified zero-CVE Rust crate stack (audited 2026-12-02)

- **XLSX create & charts:** `rust_xlsxwriter 0.105` (`MIT OR Apache-2.0`) — real `.xlsx` workbooks with live formulas (`=SUM(...)`, `=AVERAGE(...)`, arithmetic), number formats/styles, and native Excel charts (`xl/charts/chart*.xml`).
- **XLSX independent reference reader:** `calamine 0.39` (`MIT`) — parses generated & edited `.xlsx` workbooks back to verify sheet names, cell values, and formula expressions independently.
- **OOXML surgical byte-preserving ZIP/XML engine (XLSX, DOCX, PPTX):** `zip 9.9` (`MIT`, `deflate-flate2-zlib-rs`, patched against `RUSTSEC-2026-0367..0548`) + `quick-xml 0.42` (`MIT`, patched against `RUSTSEC-2026-0194..0195`). Every unmodified ZIP entry (styles, themes, slide masters, charts, drawings, media, macros) is copied byte-for-byte (verified via BLAKE3 hash equality); only the target XML part is surgically updated.
- **DOCX note (supply-chain audit):** `docx-rs 0.4.22` was audited on 2026-12-02 and excluded because it transitively pins `zip 8.6.0` (8 active RustSec CVEs: `RUSTSEC-2026-0367`, `0368`, `0369`, `0429`, `0545`, `0546`, `0547`, `0548`). Native OOXML `.docx` creation, surgical editing, and independent XML/ZIP/relationship round-trip validation over `zip 9.9` + `quick-xml 0.42` achieve full byte-level preservation with zero vulnerabilities.
- **PDF create, fill, merge, extract, round-trip:** `lopdf 0.47` (`MIT`, `default-features = false`) — real multi-page PDF creation, AcroForm field filling, multi-PDF merging, text extraction, encryption detection (rejecting encrypted PDFs cleanly without mutation), and structural round-trip parsing.
- **Optional external CLI adapters (never statically linked):**
  - `ExternalLibreOfficeRenderer` / `ExternalLibreOfficeRecalc` (`MPL-2.0` external `soffice --headless` CLI boundary, never linked).
  - `ExternalOcrBackend` (optional CLI probe; boring `TextLayerExtractFallback` via `lopdf`).
  - `Pandoc` (`GPL-2.0-or-later`) is strictly CLI-only and NEVER linked or bundled (`ADR-0014`).
- **Deterministic live preview (`NFR-016-02`):** `NativeRustPreviewRenderer` renders crisp RGBA preview frames directly from the **saved output bytes on disk** (reading back the saved XLSX via `calamine`, DOCX/PPTX via `zip` + `quick-xml`, PDF via `lopdf`) using `image`, ensuring preview always matches the persisted file even on offline/headless 3-OS CI hosts.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Real `.xlsx`, `.docx`, `.pptx`, `.pdf` artifacts with zero silent content loss and honest fidelity-loss labels. |
| II Architecture | PASS | Ports-and-adapters traits (`DocumentPreviewRenderer`, `OcrBackend`, `SpreadsheetRecalcEngine`) each with preferred + boring fallback; `axion-core` and `axion-ui` boundaries preserved (`ADR-0002`). |
| III Security | PASS | Every document read/extraction/preview/edit output is tagged `"untrusted_data": true`; `PermissionPolicy` (`ActionCategory::OfficeGenerate` / `WriteWorkspace`) enforced; VBA macros (`vbaProject.bin`) are NEVER executed; external hyperlinks are flagged as untrusted; encrypted PDFs fail closed without altering source. |
| IV Connectivity | PASS | 100% offline-capable; zero network required for document creation, editing, preview, or round-trip validation. |
| V Quality | PASS | `TST-016-01..03` test surgical byte-stability, independent `calamine`/`lopdf`/OOXML round-trip fixtures, and template style/chart preservation across Linux, Windows, and macOS CI. |
| VI Supply chain | PASS | All added crates (`rust_xlsxwriter`, `calamine`, `lopdf`, `zip 9.9`, `quick-xml 0.42`) are MIT/Apache-2.0 with 0 RustSec CVEs; `THIRD_PARTY_NOTICES.md` and runtime license registry updated (`NFR-016-04`). |
| VII UX | PASS | Workbench `Tab 7: Artifacts & Document Visual Critique` renders live saved-file preview image (`artifact-preview-frame`), visual critique badge, and artifact list. |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> tests -> evidence ledger -> G5 gate obeyed. |

## 3. Architecture and components

Implemented in `crates/axion-runtime-office/src/documents.rs` (exported via `crates/axion-runtime-office/src/lib.rs`) and wired into `crates/axion-services/src/tools.rs` (`document_generate` enabled, `available: true`):

- `DocumentFormat` (`Xlsx`, `Docx`, `Pptx`, `Pdf`) & `MemoryBudgetGuard` (`NFR-016-03`, default 32 MiB input / 100k-cell streaming guard).
- `DocumentEngine` operations:
  - `create_xlsx_workbook` (real formulas, styles, native Excel charts via `rust_xlsxwriter`) + `edit_xlsx_preserving_unmodified` (surgical `zip` + `quick-xml` cell edit preserving `xl/styles.xml`, `xl/charts/*`, unmodified sheets byte-for-byte).
  - `create_docx_document` & `edit_docx_preserving_unmodified` (surgical OOXML paragraph update preserving `word/styles.xml`, `word/theme/theme1.xml`, charts, media, macros byte-for-byte).
  - `create_pptx_template` & `clone_and_edit_pptx_template` (`ADR-0014` template-clone preserving `ppt/theme/theme1.xml`, `ppt/slideMasters/*`, `ppt/slideLayouts/*`, `ppt/charts/chart1.xml` byte-for-byte while updating slide text).
  - `create_pdf_with_form_fields`, `fill_pdf_form_fields`, `merge_pdfs`, `extract_pdf_text` (all via `lopdf`, rejecting encrypted PDFs cleanly without corrupting source).
- `DocumentInspectReport` — detects VBA macros (`has_macros`), external links (`external_links`), missing font notices (`missing_fonts`), and encrypted PDFs (`is_encrypted`).
- `RoundTripValidator` — validates saved files using independent readers (`calamine` for XLSX, `lopdf` for PDF, OOXML ZIP/XML/rels/content-types structural parser for DOCX/PPTX), computes per-entry BLAKE3 byte-stability diffs (`ByteStabilityReport`), and implements `REQ-016-02` §8 fallback (`keep_source_and_report_round_trip_failure`).
- `DocumentPreviewRenderer` trait: `ExternalLibreOfficeRenderer` (preferred CLI) + `NativeRustPreviewRenderer` (boring pure-Rust RGBA preview from saved bytes) + `FidelityLossReport` (`REQ-016-01` §8).
- `OcrBackend` trait: `ExternalTesseractOcr` (preferred CLI) + `TextLayerExtractFallback` (boring `lopdf` text layer extraction).
- `BundledToolLicenseRegistry` (`NFR-016-04`) — compiles and exposes every document engine & external CLI tool license + accepted ADR ID (`ADR-0014`).

## 4. Data model and storage

- `DocumentArtifactRecord`: path, `DocumentFormat`, `source_blake3`, `output_blake3`, `edit_operations`, `byte_stability` (`unmodified_entries_identical`, `modified_entries`), `preview_png_path`, `preview_source_blake3` (proves `preview_source_blake3 == output_blake3` per `NFR-016-02`), `round_trip_passed`, `fidelity_warnings`, `untrusted_data: true`.
- Formula DAG nodes continue indexing into `TABLE_DOCGRAPH_NODES` and `IDX_DOCGRAPH_BY_PATH` via `axion_runtime_office::xlsx::evaluate_and_index_sheet`.

## 5. Contracts

- `DocumentPreviewRenderer::render_preview(&self, saved_path: &Path) -> Result<RenderedPreview, OfficeError>`
- `OcrBackend::extract_text(&self, pdf_path: &Path) -> Result<OcrExtractionResult, OfficeError>`
- `SpreadsheetRecalcEngine::recalculate(&self, xlsx_path: &Path) -> Result<RecalcOutcome, OfficeError>`
- All tool responses returned to the agent loop carry `"untrusted_data": true` and never grant authority.

## 6. Key decisions (ADR links)

- [ADR-0001 License](../../decisions/ADR-0001-license.md)
- [ADR-0002 Crate layout](../../decisions/ADR-0002-crate-layout.md)
- [ADR-0014 Document engines](../../decisions/ADR-0014-document-engines.md)

## 7. Test strategy

- `TST-016-01` (`AC-016-01`): `crates/axion-runtime-office/tests/office_m9_acceptance.rs::tst_016_01_surgical_edits_visible_in_preview_and_unmodified_parts_byte_stable`
- `TST-016-02` (`AC-016-02`): `crates/axion-runtime-office/tests/office_m9_acceptance.rs::tst_016_02_reference_library_round_trip_fixtures_and_license_adr_registry`
- `TST-016-03` (`AC-016-03`): `crates/axion-runtime-office/tests/office_m9_acceptance.rs::tst_016_03_template_with_styles_and_charts_preserved_on_edit_and_reopen`

## 8. Fallback implementations and degradation behavior

- **Unsupported feature preservation (`REQ-016-01` §8):** Returns `ReadOnlyPreviewWithConversion` containing read-only preview pixels, conversion target hint, and explicit `FidelityLossReport` without mutating or losing source bytes.
- **Round-trip failure (`REQ-016-02` §8):** Source file remains untouched (`source_blake3` verified unchanged), best-effort output is emitted to a separate path, and a structured `RoundTripFailureIssue` fixture report is returned.
- **LibreOffice / OCR unavailable:** Automatically falls back to `NativeRustPreviewRenderer` and `TextLayerExtractFallback` with explicit notices.

## 9. Security and threat notes

- Untrusted documents (`untrusted_data: true`) cannot execute macros (`vbaProject.bin` preserved inertly or flagged), external links are surfaced for user awareness, encrypted PDFs fail closed, zip-bomb / huge-file decompression is bounded by `MemoryBudgetGuard` (`NFR-016-03`), and path traversal in ZIP entry names is rejected.

## 10. Rollout, migration, rollback

Zero breaking schema migrations in `redb`; existing `TABLE_DOCGRAPH_NODES` and `axion-runtime-office` APIs (`xlsx`, `analytics`, `publishing`) remain 100% backward compatible.

## 11. Risks and mitigations

- **Upstream `docx-rs` `zip 8.6.0` CVEs:** Mitigated by pure-Rust OOXML engine over patched `zip 9.9` + `quick-xml 0.42`; `docx-rs` can be re-evaluated once upstream updates to `zip >= 9.0.5`.
- **Optional native `pdfium` binary packaging:** Deferred behind CLI/plugin adapter boundary until `M11` installer packaging (`020`), with `lopdf 0.47` delivering full structural AcroForm fill, merge, and extract in pure Rust across all 3 OSes.

## 12. Research references

- [R11 Documents and Science](../../research/findings/R11-documents-science.md)
- [ADR-0014](../../decisions/ADR-0014-document-engines.md)
