//! AXION incremental Tree-sitter AST, Code Property Graph (CPG), and Blast-Radius engine.
//!
//! Persists symbol nodes and call/import/dependency edges in `axion-storage` (`redb`).

pub mod indexer;
pub mod parser;

pub use indexer::{BlastRadiusReport, CodeGraphEngine, CodeSymbolSlice, IndexStats};

use thiserror::Error;

/// Canonical errors emitted by `axion-codegraph`.
#[derive(Debug, Error)]
pub enum CodeGraphError {
    /// Source parsing or file-watch error (`AXION_ERR_CODEGRAPH_PARSE`).
    #[error("codegraph parse failure: {0}")]
    Parse(String),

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
            Self::Storage(err) => err.code(),
        }
    }
}
