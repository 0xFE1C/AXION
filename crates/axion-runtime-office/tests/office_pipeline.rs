//! Integration tests for `T025`: `.xlsx` formula evaluation & DocGraph persistence,
//! LaTeX/BibTeX citation checks, CSV analytics query, and mandatory visual critique gate (`INV-019`).

use axion_runtime_office::analytics::query_csv_dataset;
use axion_runtime_office::publishing::{
    CritiqueCategory, CritiqueSeverity, VisualCritiqueIssue, VisualCritiqueVerdict,
    enforce_visual_critique_gate, validate_latex_bibtex_citations,
};
use axion_runtime_office::xlsx::{CellValue, evaluate_and_index_sheet};
use axion_storage::schema::IDX_DOCGRAPH_BY_PATH;
use axion_storage::{AxionStore, next_ulid_bytes};
use std::collections::BTreeMap;
use std::fs;
use tempfile::tempdir;

#[test]
fn office_pipeline_evaluates_xlsx_indexes_docgraph_queries_csv_and_enforces_visual_critique()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("office.redb"))?;
    let ws_id = next_ulid_bytes();

    // 1. Valid .xlsx sheet: evaluates SUM & AVERAGE and indexes into TABLE_DOCGRAPH_NODES.
    let mut sheet = BTreeMap::new();
    sheet.insert("A1".into(), CellValue::Number(100.0));
    sheet.insert("A2".into(), CellValue::Number(200.0));
    sheet.insert("A3".into(), CellValue::Number(300.0));
    sheet.insert("A4".into(), CellValue::Formula("=SUM(A1:A3)".into()));
    sheet.insert("A5".into(), CellValue::Formula("=AVERAGE(A1:A3)".into()));

    let report = evaluate_and_index_sheet(&store, ws_id, "finance/q4.xlsx", "Revenue", &sheet)?;
    assert_eq!(report.formula_count, 2);
    assert_eq!(report.evaluated_values.get("A4"), Some(&600.0));
    assert_eq!(report.evaluated_values.get("A5"), Some(&200.0));

    let rtxn = store.database().begin_read()?;
    let idx = rtxn.open_multimap_table(IDX_DOCGRAPH_BY_PATH)?;
    assert_eq!(idx.get((ws_id, "finance/q4.xlsx"))?.count(), 5);

    // 2. Broken .xlsx formula (#DIV/0!) fails cleanly with AXION_ERR_OFFICE_FORMULA.
    let mut bad_sheet = BTreeMap::new();
    bad_sheet.insert("B1".into(), CellValue::Number(50.0));
    bad_sheet.insert("B2".into(), CellValue::Number(0.0));
    bad_sheet.insert("B3".into(), CellValue::Formula("=B1/B2".into()));
    let formula_err =
        evaluate_and_index_sheet(&store, ws_id, "finance/bad.xlsx", "Broken", &bad_sheet)
            .err()
            .ok_or("expected formula error")?;
    assert_eq!(formula_err.code(), "AXION_ERR_OFFICE_FORMULA");

    // 3. LaTeX + BibTeX citation verification.
    let bib = "@article{vaswani2017,\n  title={Attention Is All You Need}\n}\n";
    let ok_tex = "Transformers changed NLP \\cite{vaswani2017}.";
    assert_eq!(
        validate_latex_bibtex_citations(ok_tex, bib)?,
        vec!["vaswani2017".to_string()]
    );
    let bad_tex = "Missing cite \\cite{nonexistent2099}.";
    let cite_err = validate_latex_bibtex_citations(bad_tex, bib)
        .err()
        .ok_or("expected missing BibTeX citation error")?;
    assert_eq!(cite_err.code(), "AXION_ERR_OFFICE_COMPILE");

    // 4. Local tabular CSV analytics query respecting row limits.
    let csv_path = dir.path().join("metrics.csv");
    fs::write(
        &csv_path,
        "region,quarter,revenue\nAPAC,Q4,420\nEMEA,Q4,310\nAPAC,Q3,390\n",
    )?;
    let query = query_csv_dataset(&csv_path, Some("region"), Some("APAC"), 1)?;
    assert_eq!(query.total_rows, 2);
    assert_eq!(query.rows.len(), 1);
    assert_eq!(query.rows[0]["revenue"], 420);

    // 5. Mandatory Rendered-Page Visual Critique Gate (INV-019).
    let failed_verdict = VisualCritiqueVerdict {
        artifact_path: "deck/board_q4.pptx".into(),
        pages_inspected: 8,
        passed: false,
        issues: vec![VisualCritiqueIssue {
            page_number: 3,
            severity: CritiqueSeverity::Critical,
            category: CritiqueCategory::Overlap,
            description: "Chart legend overlaps KPI headline".into(),
            suggested_fix: Some("Move legend to bottom horizontal dock".into()),
        }],
    };
    let critique_err = enforce_visual_critique_gate(&failed_verdict)
        .err()
        .ok_or("expected visual critique block")?;
    assert_eq!(critique_err.code(), "AXION_ERR_OFFICE_VISUAL_CRITIQUE");

    let passed_verdict = VisualCritiqueVerdict {
        artifact_path: "deck/board_q4.pptx".into(),
        pages_inspected: 8,
        passed: true,
        issues: vec![],
    };
    enforce_visual_critique_gate(&passed_verdict)?;
    Ok(())
}
