//! Academic Publishing (LaTeX/Typst + BibTeX/CSL), Office Artifacts, and Mandatory
//! Rendered-Page Visual Critique Gate (`T025`, `INV-019`).

use crate::OfficeError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Severity of a defect identified by the rendered-page Visual Critique Verifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CritiqueSeverity {
    Critical,
    Major,
    Minor,
}

/// Visual defect classification (`api.yaml` `VisualCritiqueIssue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CritiqueCategory {
    Overlap,
    Clipping,
    FormulaError,
    BrokenCitation,
    Typography,
    LayoutImbalance,
}

/// Single visual critique finding tied to a rasterized output page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisualCritiqueIssue {
    pub page_number: u32,
    pub severity: CritiqueSeverity,
    pub category: CritiqueCategory,
    pub description: String,
    pub suggested_fix: Option<String>,
}

/// Aggregated visual critique verdict returned by `office.visual_critique`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisualCritiqueVerdict {
    pub artifact_path: String,
    pub pages_inspected: usize,
    pub passed: bool,
    pub issues: Vec<VisualCritiqueIssue>,
}

/// Enforces `INV-019`: rejects delivery of any `.pptx`, `.docx`, `.pdf`, `.xlsx` print area,
/// or academic manuscript unless `passed == true`, `pages_inspected > 0`, and zero `Critical`
/// defects exist.
pub fn enforce_visual_critique_gate(verdict: &VisualCritiqueVerdict) -> Result<(), OfficeError> {
    if verdict.pages_inspected == 0 {
        return Err(OfficeError::VisualCritique(format!(
            "{}: zero rendered pages inspected (INV-019 requires visual audit)",
            verdict.artifact_path
        )));
    }
    let critical_issues: Vec<String> = verdict
        .issues
        .iter()
        .filter(|i| i.severity == CritiqueSeverity::Critical)
        .map(|i| format!("p.{} [{:?}]: {}", i.page_number, i.category, i.description))
        .collect();

    if !verdict.passed || !critical_issues.is_empty() {
        return Err(OfficeError::VisualCritique(format!(
            "{} failed visual critique: {}",
            verdict.artifact_path,
            if critical_issues.is_empty() {
                "verifier marked passed = false".to_string()
            } else {
                critical_issues.join("; ")
            }
        )));
    }
    Ok(())
}

/// Cross-checks LaTeX `\cite{...}` keys against a BibTeX `.bib` file before PDF compilation.
pub fn validate_latex_bibtex_citations(
    latex_source: &str,
    bibtex_source: &str,
) -> Result<Vec<String>, OfficeError> {
    let mut defined_keys = HashSet::new();
    for line in bibtex_source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('@')
            && let Some(brace_idx) = trimmed.find('{')
        {
            let rest = &trimmed[brace_idx + 1..];
            let key = rest.split(',').next().unwrap_or("").trim();
            if !key.is_empty() {
                defined_keys.insert(key.to_string());
            }
        }
    }

    let mut cited_keys = Vec::new();
    let mut missing = Vec::new();
    let mut cursor = latex_source;
    while let Some(idx) = cursor.find("\\cite{") {
        let after = &cursor[idx + 6..];
        let Some(end) = after.find('}') else {
            return Err(OfficeError::Compile(
                "unterminated \\cite{...} command in LaTeX source".to_string(),
            ));
        };
        for raw_key in after[..end].split(',') {
            let key = raw_key.trim();
            if !key.is_empty() {
                cited_keys.push(key.to_string());
                if !defined_keys.contains(key) {
                    missing.push(key.to_string());
                }
            }
        }
        cursor = &after[end + 1..];
    }

    if !missing.is_empty() {
        return Err(OfficeError::Compile(format!(
            "unresolved BibTeX citation key(s): {}",
            missing.join(", ")
        )));
    }
    Ok(cited_keys)
}
