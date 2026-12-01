//! `.xlsx` Formula Dependency Graph, Evaluation & `redb` `TABLE_DOCGRAPH_NODES` Indexing (`T025`).

use crate::OfficeError;
use axion_storage::schema::{
    DocFormat, DocGraphNodeRecord, IDX_DOCGRAPH_BY_PATH, IdBytes, TABLE_DOCGRAPH_NODES,
};
use axion_storage::{AxionStore, encode_envelope};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Cell value stored inside a structured spreadsheet workbook model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CellValue {
    Number(f64),
    Text(String),
    Formula(String),
}

/// Evaluation summary returned by `office.xlsx_eval` (`api.yaml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XlsxEvalReport {
    pub formula_count: usize,
    pub dependency_edges: usize,
    pub evaluated_values: BTreeMap<String, f64>,
    pub error_cells: Vec<String>,
}

/// Evaluates all formulas in a sheet (`"A1"` -> [`CellValue`]), indexes the formula dependency
/// graph into `redb` (`TABLE_DOCGRAPH_NODES` + `IDX_DOCGRAPH_BY_PATH`), and rejects any
/// `#REF!`, `#DIV/0!`, `#VALUE!`, `#NAME?`, or circular error with `AXION_ERR_OFFICE_FORMULA`.
pub fn evaluate_and_index_sheet(
    store: &AxionStore,
    workspace_id: IdBytes,
    relative_path: &str,
    sheet_name: &str,
    cells: &BTreeMap<String, CellValue>,
) -> Result<XlsxEvalReport, OfficeError> {
    let mut evaluated = BTreeMap::new();
    let mut error_cells = Vec::new();
    let mut formula_count = 0usize;
    let mut dependency_edges = 0usize;
    let mut doc_nodes = Vec::new();
    let file_hash = *blake3::hash(format!("{relative_path}:{sheet_name}").as_bytes()).as_bytes();

    for (idx, (cell_ref, val)) in cells.iter().enumerate() {
        let mut deps = Vec::new();
        match val {
            CellValue::Number(n) => {
                evaluated.insert(cell_ref.clone(), *n);
            }
            CellValue::Text(s) => {
                if is_excel_error_literal(s) {
                    error_cells.push(format!("{sheet_name}!{cell_ref}: {s}"));
                }
            }
            CellValue::Formula(expr) => {
                formula_count += 1;
                deps = extract_cell_refs(expr);
                dependency_edges += deps.len();
                let mut visiting = HashSet::new();
                match eval_cell(cell_ref, cells, &mut visiting) {
                    Ok(v) => {
                        evaluated.insert(cell_ref.clone(), v);
                    }
                    Err(err_tok) => {
                        error_cells.push(format!("{sheet_name}!{cell_ref}: {err_tok}"));
                    }
                }
            }
        }

        doc_nodes.push(DocGraphNodeRecord {
            node_id: u64::try_from(idx + 1).unwrap_or(1),
            workspace_id,
            relative_path: relative_path.to_string(),
            format: DocFormat::Xlsx,
            locator: format!("{sheet_name}!{cell_ref}"),
            summary: format!("{val:?}"),
            dependencies: deps,
            file_hash,
        });
    }

    // Persist DocGraph formula DAG into redb atomically.
    {
        let _guard = store.lock_writer();
        let write_txn = store
            .database()
            .begin_write()
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        {
            let mut tbl = write_txn
                .open_table(TABLE_DOCGRAPH_NODES)
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            let mut idx = write_txn
                .open_multimap_table(IDX_DOCGRAPH_BY_PATH)
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            for node in &doc_nodes {
                let bytes = encode_envelope(node)?;
                tbl.insert((workspace_id, node.node_id), bytes.as_slice())
                    .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
                idx.insert((workspace_id, relative_path), node.node_id)
                    .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            }
        }
        write_txn
            .commit()
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
    }

    if !error_cells.is_empty() {
        return Err(OfficeError::Formula(format!(
            "formula audit failed on {} cell(s): {}",
            error_cells.len(),
            error_cells.join("; ")
        )));
    }

    Ok(XlsxEvalReport {
        formula_count,
        dependency_edges,
        evaluated_values: evaluated,
        error_cells,
    })
}

fn is_excel_error_literal(s: &str) -> bool {
    matches!(
        s.trim(),
        "#REF!" | "#DIV/0!" | "#VALUE!" | "#NAME?" | "#N/A" | "#NUM!"
    )
}

fn eval_cell(
    cell_ref: &str,
    cells: &BTreeMap<String, CellValue>,
    visiting: &mut HashSet<String>,
) -> Result<f64, String> {
    if !visiting.insert(cell_ref.to_string()) {
        return Err("#REF! (circular formula)".to_string());
    }
    let res = match cells.get(cell_ref) {
        Some(CellValue::Number(n)) => Ok(*n),
        Some(CellValue::Text(s)) => {
            if is_excel_error_literal(s) {
                Err(s.clone())
            } else {
                s.parse::<f64>().map_err(|_| "#VALUE!".to_string())
            }
        }
        Some(CellValue::Formula(expr)) => eval_formula_expr(expr, cells, visiting),
        None => Err(format!("#REF! (missing cell {cell_ref})")),
    };
    visiting.remove(cell_ref);
    res
}

fn eval_formula_expr(
    raw: &str,
    cells: &BTreeMap<String, CellValue>,
    visiting: &mut HashSet<String>,
) -> Result<f64, String> {
    let trimmed = raw.trim();
    if is_excel_error_literal(trimmed) {
        return Err(trimmed.to_string());
    }
    let expr = trimmed.strip_prefix('=').unwrap_or(trimmed).trim();

    if let Some(inner) = strip_func(expr, "SUM") {
        let vals = resolve_range_or_list(inner, cells, visiting)?;
        return Ok(vals.into_iter().sum());
    }
    if let Some(inner) = strip_func(expr, "AVERAGE").or_else(|| strip_func(expr, "AVG")) {
        let vals = resolve_range_or_list(inner, cells, visiting)?;
        if vals.is_empty() {
            return Err("#DIV/0!".to_string());
        }
        return Ok(vals.iter().sum::<f64>() / vals.len() as f64);
    }

    // Binary arithmetic: +, -, *, /
    for op in ['+', '-', '*', '/'] {
        if let Some((lhs, rhs)) = expr.split_once(op) {
            let a = resolve_operand(lhs.trim(), cells, visiting)?;
            let b = resolve_operand(rhs.trim(), cells, visiting)?;
            return match op {
                '+' => Ok(a + b),
                '-' => Ok(a - b),
                '*' => Ok(a * b),
                '/' => {
                    if b == 0.0 {
                        Err("#DIV/0!".to_string())
                    } else {
                        Ok(a / b)
                    }
                }
                _ => Err("#VALUE!".to_string()),
            };
        }
    }

    resolve_operand(expr, cells, visiting)
}

fn strip_func<'a>(expr: &'a str, name: &str) -> Option<&'a str> {
    let upper = expr.to_ascii_uppercase();
    let prefix = format!("{name}(");
    if upper.starts_with(&prefix) && expr.ends_with(')') {
        Some(&expr[prefix.len()..expr.len() - 1])
    } else {
        None
    }
}

fn resolve_range_or_list(
    inner: &str,
    cells: &BTreeMap<String, CellValue>,
    visiting: &mut HashSet<String>,
) -> Result<Vec<f64>, String> {
    let mut vals = Vec::new();
    for part in inner.split(',') {
        let p = part.trim();
        if let Some((start, end)) = p.split_once(':') {
            for r in expand_col_range(start.trim(), end.trim())? {
                vals.push(eval_cell(&r, cells, visiting)?);
            }
        } else {
            vals.push(resolve_operand(p, cells, visiting)?);
        }
    }
    Ok(vals)
}

fn resolve_operand(
    tok: &str,
    cells: &BTreeMap<String, CellValue>,
    visiting: &mut HashSet<String>,
) -> Result<f64, String> {
    if is_excel_error_literal(tok) {
        return Err(tok.to_string());
    }
    if let Ok(num) = tok.parse::<f64>() {
        return Ok(num);
    }
    if is_cell_ref(tok) {
        return eval_cell(tok, cells, visiting);
    }
    Err(format!("#NAME? ({tok})"))
}

fn expand_col_range(start: &str, end: &str) -> Result<Vec<String>, String> {
    let (sc, sr) = split_cell_ref(start).ok_or_else(|| format!("#REF! ({start})"))?;
    let (ec, er) = split_cell_ref(end).ok_or_else(|| format!("#REF! ({end})"))?;
    if sc != ec || sr > er {
        return Err(format!("#REF! ({start}:{end})"));
    }
    Ok((sr..=er).map(|row| format!("{sc}{row}")).collect())
}

fn split_cell_ref(tok: &str) -> Option<(&str, u32)> {
    let split_idx = tok.find(|c: char| c.is_ascii_digit())?;
    let (col, row_str) = tok.split_at(split_idx);
    if col.is_empty() || !col.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let row = row_str.parse::<u32>().ok()?;
    Some((col, row))
}

fn is_cell_ref(tok: &str) -> bool {
    split_cell_ref(tok).is_some()
}

fn extract_cell_refs(expr: &str) -> Vec<String> {
    let mut refs = Vec::new();
    for tok in expr.split(|c: char| !c.is_ascii_alphanumeric()) {
        if is_cell_ref(tok) && !refs.iter().any(|r| r == tok) {
            refs.push(tok.to_string());
        }
    }
    refs
}
