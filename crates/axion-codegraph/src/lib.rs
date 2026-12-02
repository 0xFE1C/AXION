//! AXION incremental Tree-sitter AST, Bounded 3-Layer Code Property Graph (CPG),
//! Managed LSP 3.18 stdio adapter, and Blast-Radius engine (`Feature 018`, `ADR-0016`).
//!
//! Resolves baseline R00/R12 Issue `#2`: eliminates bare-name call broadcasting, prunes all
//! stale outgoing/incoming edges on file reparse/deletion, avoids full re-reads via file stat
//! caching + O(changed files) updates, adds monotonic `revision` tracking, and recovers cleanly
//! from index corruption.

pub mod indexer;
pub mod lsp;
pub mod parser;

pub use indexer::{
    BackgroundIndexProgress, BlastRadiusReport, CodeGraphEngine, CodeSymbolSlice, CpgEdgeKind,
    CpgEdgeRecord, CpgQueryResult, EdgeResolutionSource, IndexHealthReport, IndexStats, QueryDepth,
    WorkspaceRevisionState,
};
pub use lsp::{
    LspClient, LspDownloadConsent, LspLanguage, LspLocation, LspManager, LspServerSpec,
    StdioJsonRpcLspClient, TreeSitterFallbackResolver,
};

use thiserror::Error;

/// Canonical errors emitted by `axion-codegraph`.
#[derive(Debug, Error)]
pub enum CodeGraphError {
    /// Source parsing or file-watch error (`AXION_ERR_CODEGRAPH_PARSE`).
    #[error("codegraph parse failure: {0}")]
    Parse(String),

    /// LSP transport, framing, or server crash error (`AXION_ERR_CODEGRAPH_LSP`).
    #[error("LSP error: {0}")]
    Lsp(String),

    /// Attempted to download an LSP binary without explicit user consent (`NFR-018-03`).
    #[error("LSP download requires explicit user consent: {0}")]
    LspConsentRequired(String),

    /// Corrupted codegraph index detected (`NFR-018-04`).
    #[error("codegraph index corruption detected: {0}")]
    IndexCorrupted(String),

    /// File language is unsupported by installed Tree-sitter grammars (§7).
    #[error("unsupported language for path: {0}")]
    UnsupportedLanguage(String),

    /// Storage persistence error propagated from `axion-storage`.
    #[error(transparent)]
    Storage(#[from] axion_storage::StorageError),
}

impl CodeGraphError {
    /// Returns the canonical `AXION_ERR_*` code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Parse(_) => "AXION_ERR_CODEGRAPH_PARSE",
            Self::Lsp(_) => "AXION_ERR_CODEGRAPH_LSP",
            Self::LspConsentRequired(_) => "AXION_ERR_CODEGRAPH_LSP_CONSENT",
            Self::IndexCorrupted(_) => "AXION_ERR_CODEGRAPH_CORRUPT",
            Self::UnsupportedLanguage(_) => "AXION_ERR_CODEGRAPH_UNSUPPORTED_LANG",
            Self::Storage(err) => err.code(),
        }
    }
}
