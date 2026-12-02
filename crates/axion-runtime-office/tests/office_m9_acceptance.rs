//! Milestone M9 Office & Documents Acceptance Tests (`Feature 016`, `ADR-0014`).
//!
//! Covers:
//! - `TST-016-01` (`AC-016-01`): Surgical edits visible in live preview; unmodified parts byte-stable.
//! - `TST-016-02` (`AC-016-02`): Reference-library round-trip fixtures + bundled-tool license/ADR registry.
//! - `TST-016-03` (`AC-016-03`): Template with styles and charts preserved on edit and reopen.

#![allow(clippy::expect_used)]

use axion_core::PermissionTier;
use axion_core::permissions::{ActionCategory, PermissionPolicy};
use axion_runtime_office::documents::{
    DocumentFormat, DocumentPreviewRenderer, DocxDocumentSpec, ExternalLibreOfficeRenderer,
    ExternalOcrBackend, MemoryBudgetGuard, NativeRustPreviewRenderer, OcrBackend, PptxSlideSpec,
    PptxTemplateSpec, RoundTripOutcome, TextLayerExtractFallback, XlsxCellSpec, XlsxChartKind,
    XlsxChartSpec, XlsxSheetSpec, bundled_tool_license_registry, clone_and_edit_pptx_slide,
    create_docx_document, create_pdf_document, create_pptx_template, create_xlsx_workbook,
    degrade_to_read_only_preview, edit_docx_preserving_unmodified,
    edit_xlsx_numeric_cell_preserving_unmodified, enforce_office_permission, extract_pdf_report,
    fill_pdf_form_fields, hash_file_blake3, inspect_ooxml_package, mark_pdf_encrypted_fixture,
    merge_pdfs, read_pdf_form_fields, read_xlsx_with_calamine, save_preview_png,
    validate_round_trip_or_preserve_source,
};
use std::collections::BTreeMap;
use tempfile::tempdir;

#[test]
fn tst_016_01_surgical_edits_visible_in_preview_and_unmodified_parts_byte_stable() {
    let dir = tempdir().expect("tempdir");
    let guard = MemoryBudgetGuard::default();

    // Permission policy check (`TASK-016-04`): ReadOnly denies office mutation; WorkspaceWrite allows.
    let ro_policy = PermissionPolicy::new(PermissionTier::ReadOnly);
    let ww_policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    let target = dir.path().join("report.docx");
    assert!(
        enforce_office_permission(&ro_policy, ActionCategory::OfficeGenerate, &target).is_err()
    );
    assert!(enforce_office_permission(&ww_policy, ActionCategory::OfficeGenerate, &target).is_ok());

    // 1. Create source DOCX with styles, theme, chart, external link, and inert macro fixture.
    let src_docx = dir.path().join("source.docx");
    let out_docx = dir.path().join("edited.docx");
    create_docx_document(
        &src_docx,
        &DocxDocumentSpec {
            title: "AXION Q4 Operations Brief".into(),
            paragraphs: vec![
                "Revenue target for Q4 is USD 4.2M across all regions.".into(),
                "Security posture remains zero-trust with hardware keychain storage.".into(),
            ],
            include_chart: true,
            external_links: vec!["https://example.org/untrusted-link".into()],
            include_inert_macro_stub: true,
        },
    )
    .expect("create docx");

    // Edit one paragraph surgically; unmodified parts (styles, theme, chart, vbaProject.bin) MUST be byte-identical.
    let stability =
        edit_docx_preserving_unmodified(&src_docx, &out_docx, "USD 4.2M", "USD 5.8M", guard)
            .expect("edit docx");
    assert!(stability.all_unmodified_byte_stable);
    assert_eq!(stability.modified_entries, vec!["word/document.xml"]);
    assert!(
        stability
            .byte_identical_entries
            .contains(&"word/styles.xml".to_string())
    );
    assert!(
        stability
            .byte_identical_entries
            .contains(&"word/theme/theme1.xml".to_string())
    );
    assert!(
        stability
            .byte_identical_entries
            .contains(&"word/charts/chart1.xml".to_string())
    );
    assert!(
        stability
            .byte_identical_entries
            .contains(&"word/vbaProject.bin".to_string())
    );

    // 2. Render preview directly from saved bytes (`NFR-016-02` preview matches saved file).
    let renderer = NativeRustPreviewRenderer;
    let preview = renderer
        .render_preview(&out_docx, DocumentFormat::Docx, guard)
        .expect("render docx preview");
    assert!(preview.untrusted_data);
    assert_eq!(
        preview.saved_file_blake3,
        hash_file_blake3(&out_docx).expect("hash out_docx")
    );
    assert!(
        preview.preview_lines.iter().any(|l| l.contains("USD 5.8M")),
        "edited content must be visible in preview"
    );
    assert!(
        preview
            .preview_lines
            .iter()
            .any(|l| l.contains("zero-trust")),
        "unmodified paragraph must remain visible"
    );
    assert!(
        preview
            .fidelity_warnings
            .iter()
            .any(|w| w.contains("VBA macro"))
    );
    assert!(
        preview
            .fidelity_warnings
            .iter()
            .any(|w| w.contains("External links"))
    );

    let preview_png = dir.path().join("docx-preview.png");
    save_preview_png(&preview, &preview_png).expect("save preview png");
    assert!(preview_png.exists());

    // 3. Test REQ-016-01 §8 fallback: read-only preview + conversion path + labeled fidelity loss.
    let degraded = degrade_to_read_only_preview(
        &src_docx,
        DocumentFormat::Docx,
        "Embedded OLE SmartArt Diagram",
        "Export to PDF/SVG via LibreOffice headless",
        &ExternalLibreOfficeRenderer::default(),
        guard,
    )
    .expect("degrade read-only preview");
    assert!(degraded.fidelity_loss_label.contains("SmartArt"));
    assert_eq!(
        degraded.source_preserved_blake3,
        hash_file_blake3(&src_docx).expect("hash src unchanged")
    );

    // 4. Test encrypted PDF fail-closed edge case (§7) and memory budget guard (`NFR-016-03`).
    let plain_pdf = dir.path().join("plain.pdf");
    let enc_pdf = dir.path().join("encrypted.pdf");
    create_pdf_document(
        &plain_pdf,
        "Confidential Report",
        &[vec!["Line 1".into()]],
        &[("signer".into(), "".into())],
    )
    .expect("create pdf");
    mark_pdf_encrypted_fixture(&plain_pdf, &enc_pdf).expect("mark encrypted");
    let enc_err = fill_pdf_form_fields(
        &enc_pdf,
        &dir.path().join("should_not_exist.pdf"),
        &BTreeMap::from([("signer".into(), "Alice".into())]),
        guard,
    )
    .expect_err("encrypted PDF must fail closed");
    assert_eq!(enc_err.code(), "AXION_ERR_OFFICE_ENCRYPTED_PDF");

    let tiny_guard = MemoryBudgetGuard {
        max_file_bytes: 16,
        ..MemoryBudgetGuard::default()
    };
    let mem_err = inspect_ooxml_package(&out_docx, tiny_guard)
        .expect_err("tiny memory guard must reject oversized doc");
    assert_eq!(mem_err.code(), "AXION_ERR_OFFICE_MEMORY_BUDGET");
}

#[test]
fn tst_016_02_reference_library_round_trip_fixtures_and_license_adr_registry() {
    let dir = tempdir().expect("tempdir");
    let guard = MemoryBudgetGuard::default();

    // 1. XLSX fixture created with `rust_xlsxwriter` -> round-tripped independently with `calamine`.
    let xlsx_path = dir.path().join("finance_q4.xlsx");
    create_xlsx_workbook(
        &xlsx_path,
        &[XlsxSheetSpec {
            name: "Revenue".into(),
            headers: vec!["Quarter".into(), "Amount".into()],
            rows: vec![
                vec![XlsxCellSpec::Text("Q1".into()), XlsxCellSpec::Number(120.0)],
                vec![XlsxCellSpec::Text("Q2".into()), XlsxCellSpec::Number(180.0)],
                vec![XlsxCellSpec::Text("Q3".into()), XlsxCellSpec::Number(240.0)],
                vec![
                    XlsxCellSpec::Text("Total".into()),
                    XlsxCellSpec::Formula {
                        formula: "=SUM(B2:B4)".into(),
                        cached: Some(540.0),
                    },
                ],
                vec![
                    XlsxCellSpec::Text("Average".into()),
                    XlsxCellSpec::Formula {
                        formula: "=AVERAGE(B2:B4)".into(),
                        cached: Some(180.0),
                    },
                ],
            ],
            chart: Some(XlsxChartSpec {
                title: "Quarterly Revenue".into(),
                kind: XlsxChartKind::Column,
                categories_range: "Revenue!$A$2:$A$4".into(),
                values_range: "Revenue!$B$2:$B$4".into(),
                anchor_cell: "D2".into(),
            }),
        }],
    )
    .expect("create xlsx");

    let xlsx_rt =
        validate_round_trip_or_preserve_source(None, &xlsx_path, DocumentFormat::Xlsx, guard)
            .expect("xlsx round-trip");
    assert!(matches!(xlsx_rt, RoundTripOutcome::Passed { .. }));
    let rb = read_xlsx_with_calamine(&xlsx_path, guard).expect("calamine read");
    assert_eq!(rb.sheet_names, vec!["Revenue"]);
    assert_eq!(
        rb.formulas_by_sheet["Revenue"]
            .get("B5")
            .map(String::as_str),
        Some("SUM(B2:B4)")
    );
    assert_eq!(
        rb.formulas_by_sheet["Revenue"]
            .get("B6")
            .map(String::as_str),
        Some("AVERAGE(B2:B4)")
    );

    // 2. PDF create + AcroForm fill + merge + text extraction + OCR fallback via `lopdf`.
    let pdf_a = dir.path().join("form_a.pdf");
    let pdf_a_filled = dir.path().join("form_a_filled.pdf");
    let pdf_b = dir.path().join("appendix_b.pdf");
    let pdf_merged = dir.path().join("merged.pdf");

    create_pdf_document(
        &pdf_a,
        "AXION Vendor Approval Form",
        &[vec!["Section 1: Sign-off packet".into()]],
        &[
            ("reviewer_name".into(), "".into()),
            ("approval_status".into(), "PENDING".into()),
        ],
    )
    .expect("create pdf_a");
    let filled = fill_pdf_form_fields(
        &pdf_a,
        &pdf_a_filled,
        &BTreeMap::from([
            ("reviewer_name".into(), "Dr. Nadia Rahman".into()),
            ("approval_status".into(), "APPROVED".into()),
        ]),
        guard,
    )
    .expect("fill pdf form");
    assert_eq!(filled.len(), 2);
    let read_fields = read_pdf_form_fields(&pdf_a_filled, guard).expect("read filled fields");
    assert_eq!(
        read_fields.get("reviewer_name").map(String::as_str),
        Some("Dr. Nadia Rahman")
    );
    assert_eq!(
        read_fields.get("approval_status").map(String::as_str),
        Some("APPROVED")
    );

    create_pdf_document(
        &pdf_b,
        "Appendix B: Financial Tables",
        &[vec!["Verified against Q4 ledger.".into()]],
        &[],
    )
    .expect("create pdf_b");
    let merged_pages =
        merge_pdfs(&[&pdf_a_filled, &pdf_b], &pdf_merged, guard).expect("merge pdfs");
    assert_eq!(merged_pages, 2);

    let pdf_rt =
        validate_round_trip_or_preserve_source(None, &pdf_merged, DocumentFormat::Pdf, guard)
            .expect("pdf round-trip");
    assert!(matches!(pdf_rt, RoundTripOutcome::Passed { .. }));
    let extracted = extract_pdf_report(&pdf_merged, guard).expect("extract merged pdf");
    assert_eq!(extracted.page_count, 2);
    assert!(extracted.untrusted_data);
    assert!(extracted.extracted_text.contains("Sign-off packet"));
    assert!(extracted.extracted_text.contains("Appendix B"));

    let ocr_fallback = TextLayerExtractFallback
        .extract_text(&pdf_merged, guard)
        .expect("text layer fallback");
    assert!(ocr_fallback.untrusted_data);
    assert!(ocr_fallback.text.contains("Appendix B"));
    let ocr_ext = ExternalOcrBackend::default()
        .extract_text(&pdf_merged, guard)
        .expect("external ocr fallback");
    assert!(!ocr_ext.notices.is_empty());

    // 3. REQ-016-02 §8 fallback: when round-trip fails, source remains untouched + fixture issue emitted.
    let corrupted_out = dir.path().join("corrupted.xlsx");
    std::fs::write(&corrupted_out, b"not-a-valid-zip").expect("write bad output");
    let src_hash_before = hash_file_blake3(&xlsx_path).expect("hash source");
    let failed_rt = validate_round_trip_or_preserve_source(
        Some(&xlsx_path),
        &corrupted_out,
        DocumentFormat::Xlsx,
        guard,
    )
    .expect("failed round-trip handled gracefully");
    match failed_rt {
        RoundTripOutcome::FailedPreservingSource {
            source_blake3_intact,
            issue_fixture_summary,
            ..
        } => {
            assert_eq!(source_blake3_intact, src_hash_before);
            assert!(issue_fixture_summary.contains("source preserved untouched"));
        }
        other => panic!("expected FailedPreservingSource, got {other:?}"),
    }

    // 4. Verify `NFR-016-04` bundled-tool license registry & accepted ADRs (Pandoc never linked).
    let registry = bundled_tool_license_registry();
    assert!(registry.len() >= 8);
    assert!(
        registry
            .iter()
            .all(|r| !r.spdx_license.is_empty() && r.accepted_adr.starts_with("ADR-"))
    );
    let pandoc = registry
        .iter()
        .find(|r| r.name == "Pandoc")
        .expect("Pandoc entry present");
    assert!(!pandoc.statically_linked);
}

#[test]
fn tst_016_03_template_with_styles_and_charts_preserved_on_edit_and_reopen() {
    let dir = tempdir().expect("tempdir");
    let guard = MemoryBudgetGuard::default();

    // 1. XLSX template with styles + chart: surgically edit B2 from 100 -> 250; verify styles,
    //    chart XML, and formula preserved byte-for-byte on reopen with `calamine`.
    let tpl_xlsx = dir.path().join("template.xlsx");
    let edited_xlsx = dir.path().join("edited.xlsx");
    create_xlsx_workbook(
        &tpl_xlsx,
        &[XlsxSheetSpec {
            name: "KPI".into(),
            headers: vec!["Month".into(), "Users".into()],
            rows: vec![
                vec![
                    XlsxCellSpec::Text("Jan".into()),
                    XlsxCellSpec::Number(100.0),
                ],
                vec![
                    XlsxCellSpec::Text("Feb".into()),
                    XlsxCellSpec::Number(150.0),
                ],
                vec![
                    XlsxCellSpec::Text("Sum".into()),
                    XlsxCellSpec::Formula {
                        formula: "=SUM(B2:B3)".into(),
                        cached: Some(250.0),
                    },
                ],
            ],
            chart: Some(XlsxChartSpec {
                title: "Active Users".into(),
                kind: XlsxChartKind::Line,
                categories_range: "KPI!$A$2:$A$3".into(),
                values_range: "KPI!$B$2:$B$3".into(),
                anchor_cell: "D2".into(),
            }),
        }],
    )
    .expect("create template xlsx");

    let xlsx_stab = edit_xlsx_numeric_cell_preserving_unmodified(
        &tpl_xlsx,
        &edited_xlsx,
        1,
        "B2",
        250.0,
        guard,
    )
    .expect("surgical xlsx edit");
    assert!(xlsx_stab.all_unmodified_byte_stable);
    assert!(
        xlsx_stab
            .byte_identical_entries
            .iter()
            .any(|e| e == "xl/styles.xml")
    );
    assert!(
        xlsx_stab
            .byte_identical_entries
            .iter()
            .any(|e| e.starts_with("xl/charts/chart"))
    );

    let reopened_xlsx = read_xlsx_with_calamine(&edited_xlsx, guard).expect("reopen edited xlsx");
    assert_eq!(
        reopened_xlsx.cells_by_sheet["KPI"]
            .get("B2")
            .map(String::as_str),
        Some("250")
    );
    assert_eq!(
        reopened_xlsx.formulas_by_sheet["KPI"]
            .get("B4")
            .map(String::as_str),
        Some("SUM(B2:B3)")
    );

    // 2. PPTX template with theme, slideMaster, slideLayout, chart, and 2 slides (`ADR-0014`).
    let tpl_pptx = dir.path().join("board_template.pptx");
    let edited_pptx = dir.path().join("board_q4.pptx");
    create_pptx_template(
        &tpl_pptx,
        &PptxTemplateSpec {
            theme_name: "AXION Executive Midnight".into(),
            slides: vec![
                PptxSlideSpec {
                    title: "Q4 Executive Summary".into(),
                    bullets: vec![
                        "ARR placeholder: {{ARR_VALUE}}".into(),
                        "Zero security regressions across 3 OSes".into(),
                    ],
                },
                PptxSlideSpec {
                    title: "Architecture Roadmap".into(),
                    bullets: vec!["M9 Office & Scientific Engines".into()],
                },
            ],
            include_chart: true,
        },
    )
    .expect("create pptx template");

    let pptx_stab = clone_and_edit_pptx_slide(
        &tpl_pptx,
        &edited_pptx,
        1,
        "{{ARR_VALUE}}",
        "$12.4M (+38% YoY)",
        guard,
    )
    .expect("clone and edit pptx");
    assert!(pptx_stab.all_unmodified_byte_stable);
    assert_eq!(pptx_stab.modified_entries, vec!["ppt/slides/slide1.xml"]);
    assert!(
        pptx_stab
            .byte_identical_entries
            .contains(&"ppt/theme/theme1.xml".to_string())
    );
    assert!(
        pptx_stab
            .byte_identical_entries
            .contains(&"ppt/charts/chart1.xml".to_string())
    );
    assert!(
        pptx_stab
            .byte_identical_entries
            .contains(&"ppt/slides/slide2.xml".to_string())
    );

    let pptx_inspect = inspect_ooxml_package(&edited_pptx, guard).expect("reopen pptx");
    assert!(pptx_inspect.has_styles_or_theme);
    assert_eq!(pptx_inspect.chart_parts, vec!["ppt/charts/chart1.xml"]);
    assert!(
        pptx_inspect
            .extracted_text
            .iter()
            .any(|t| t.contains("$12.4M (+38% YoY)"))
    );
    assert!(
        pptx_inspect
            .extracted_text
            .iter()
            .any(|t| t.contains("Architecture Roadmap"))
    );
}
