//! AXION Office, Data Analytics & Academic Publishing runtime.
//!
//! Handles `.xlsx` formula dependency graphs & evaluation, real `.xlsx`/`.docx`/`.pptx`/`.pdf`
//! creation, surgical byte-preserving edits, live preview rendering, reference-library round-trip
//! validation (`Feature 016`, `ADR-0014`), Typst/LaTeX scientific writing with BibTeX/CSL
//! citations, figure generation, linting, and Typst fallback (`Feature 017`, `ADR-0015`), local
//! tabular analytics, and the mandatory rendered-page visual critique loop (`INV-019`).

pub mod analytics;
pub mod documents;
pub mod publishing;
pub mod scientific;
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

    /// Document format parse/write/OOXML structure failure (`AXION_ERR_OFFICE_FORMAT`).
    #[error("document format error: {0}")]
    DocumentFormat(String),

    /// Encrypted PDF rejected cleanly without mutating source (`AXION_ERR_OFFICE_ENCRYPTED_PDF`).
    #[error("encrypted PDF cannot be edited without decryption credentials: {0}")]
    EncryptedPdf(String),

    /// File or archive exceeded bounded memory guard (`NFR-016-03`, `AXION_ERR_OFFICE_MEMORY_BUDGET`).
    #[error("document exceeds memory budget: {0}")]
    MemoryBudgetExceeded(String),

    /// Round-trip verification failed (`AXION_ERR_OFFICE_ROUND_TRIP`).
    #[error("document round-trip verification failed: {0}")]
    RoundTripFailed(String),

    /// Active permission policy denied office mutation (`AXION_ERR_PERMISSION_DENIED`).
    #[error("office operation denied by permission policy: {0}")]
    PermissionDenied(String),

    /// Underlying filesystem I/O failure (`AXION_ERR_OFFICE_IO`).
    #[error("document I/O error: {0}")]
    Io(String),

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
            Self::DocumentFormat(_) => "AXION_ERR_OFFICE_FORMAT",
            Self::EncryptedPdf(_) => "AXION_ERR_OFFICE_ENCRYPTED_PDF",
            Self::MemoryBudgetExceeded(_) => "AXION_ERR_OFFICE_MEMORY_BUDGET",
            Self::RoundTripFailed(_) => "AXION_ERR_OFFICE_ROUND_TRIP",
            Self::PermissionDenied(_) => "AXION_ERR_PERMISSION_DENIED",
            Self::Io(_) => "AXION_ERR_OFFICE_IO",
            Self::Storage(err) => err.code(),
        }
    }
}
