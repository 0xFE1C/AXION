//! Local Tabular Data Analytics Query Engine (`office.analytics_query`, `T025`).

use crate::OfficeError;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;

/// Tabular query output returned by `office.analytics_query` (`api.yaml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalyticsQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Map<String, Value>>,
    pub total_rows: usize,
}

/// Executes deterministic local CSV/tabular filtering, projection, and row-limited extraction.
pub fn query_csv_dataset(
    csv_path: &Path,
    filter_column: Option<&str>,
    filter_equals: Option<&str>,
    row_limit: usize,
) -> Result<AnalyticsQueryResult, OfficeError> {
    let raw = fs::read_to_string(csv_path)
        .map_err(|err| OfficeError::Compile(format!("read {}: {err}", csv_path.display())))?;
    let mut lines = raw.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Ok(AnalyticsQueryResult {
            columns: vec![],
            rows: vec![],
            total_rows: 0,
        });
    };

    let columns: Vec<String> = header_line
        .split(',')
        .map(|s| s.trim().trim_matches('"').to_string())
        .collect();

    let mut matched = Vec::new();
    for line in lines {
        let fields: Vec<String> = line
            .split(',')
            .map(|s| s.trim().trim_matches('"').to_string())
            .collect();
        let mut row = Map::new();
        for (i, col) in columns.iter().enumerate() {
            let raw_val = fields.get(i).cloned().unwrap_or_default();
            let json_val = if let Ok(n) = raw_val.parse::<i64>() {
                Value::from(n)
            } else if let Ok(f) = raw_val.parse::<f64>() {
                Value::from(f)
            } else {
                Value::String(raw_val)
            };
            row.insert(col.clone(), json_val);
        }

        if let (Some(col), Some(expected)) = (filter_column, filter_equals) {
            let actual = row
                .get(col)
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_default();
            if actual != expected {
                continue;
            }
        }
        matched.push(row);
    }

    let total_rows = matched.len();
    matched.truncate(row_limit.max(1));

    Ok(AnalyticsQueryResult {
        columns,
        rows: matched,
        total_rows,
    })
}
