//! AXION Office, Data Analytics & Academic Publishing runtime.
//!
//! Handles `.xlsx` formula dependency graphs & evaluation, `.docx`/`.pptx`,
//! Chromium HTML-to-PDF, LaTeX/Typst with BibTeX/CSL, local tabular analytics,
//! and the mandatory rendered-page visual critique loop (`INV-019`).

pub mod analytics;
pub mod publishing;
pub mod xlsx;

use thiserror::Error;

/// Canonical errors emitted by `axion-runtime-office`.
#[derive(Debug, Error)]
pub enum OfficeError {
    /// `.xlsx` formula evaluation produced an error cell (`AXION_ERR_OFFICE_FORMULA`).
    #[error("spreadsheet formula error: {0}")]
    Formula(String),

    /// LaTeX/Typst/BibTeX/PDF compilation failed (`AXION_ERR_OFFICE_COMPILE`).
    #[error("document compilation error: {0}")]
    Compile(String),

    /// Rendered-page visual critique rejected artifact (`AXION_ERR_OFFICE_VISUAL_CRITIQUE`).
    #[error("rendered visual critique failed: {0}")]
    VisualCritique(String),

    /// Storage error propagated from `axion-storage`.
    #[error(transparent)]
    Storage(#[from] axion_storage::StorageError),
}

impl OfficeError {
    /// Returns the canonical `AXION_ERR_*` code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Formula(_) => "AXION_ERR_OFFICE_FORMULA",
            Self::Compile(_) => "AXION_ERR_OFFICE_COMPILE",
            Self::VisualCritique(_) => "AXION_ERR_OFFICE_VISUAL_CRITIQUE",
            Self::Storage(err) => err.code(),
        }
    }
}
