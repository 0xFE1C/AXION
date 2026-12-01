//! AXION embedded `redb` ACID storage engine.
//!
//! Implements the canonical storage contract defined in
//! `.agent/specs/03-contracts/schema.rs` and `.agent/specs/03-contracts/domain-types.md`.

pub mod codec;
pub mod migrations;
pub mod savepoint;
pub mod schema;
pub mod store;

pub use codec::{decode_envelope, encode_envelope, encode_envelope_with_version};
pub use migrations::MigrationReport;
pub use store::{
    AxionStore, QuarantinedSegment, RecoveryReport, SearchOutcome, SessionExportDocument, now_ms,
};

use thiserror::Error;

/// Canonical typed errors emitted by `axion-storage`, mapped to `AXION_ERR_*` codes.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Failed to open or exclusively lock `~/.axion/axion.redb` (`AXION_ERR_STORAGE_OPEN`).
    #[error("storage open failed: {0}")]
    Open(String),

    /// Envelope magic or `blake3` integrity verification failed (`AXION_ERR_STORAGE_CORRUPT`).
    #[error("storage integrity violation: {0}")]
    Corrupt(String),

    /// Schema migration failed (`AXION_ERR_STORAGE_MIGRATION`).
    #[error("storage migration failed: {0}")]
    Migration(String),

    /// Persistent `redb::Savepoint` handle missing (`AXION_ERR_SAVEPOINT_NOT_FOUND`).
    #[error("savepoint not found: {0}")]
    SavepointNotFound(String),

    /// Underlying `redb` transaction or table error.
    #[error("redb error: {0}")]
    Redb(String),

    /// Binary `postcard` serialization error.
    #[error("serialization error: {0}")]
    Codec(String),
}

impl StorageError {
    /// Returns the canonical `AXION_ERR_*` identifier defined in `domain-types.md`.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Open(_) => "AXION_ERR_STORAGE_OPEN",
            Self::Corrupt(_) => "AXION_ERR_STORAGE_CORRUPT",
            Self::Migration(_) => "AXION_ERR_STORAGE_MIGRATION",
            Self::SavepointNotFound(_) => "AXION_ERR_SAVEPOINT_NOT_FOUND",
            Self::Redb(_) | Self::Codec(_) => "AXION_ERR_STORAGE_CORRUPT",
        }
    }
}

/// Generates a new big-endian 128-bit ULID key (`schema::IdBytes`).
#[must_use]
pub fn next_ulid_bytes() -> schema::IdBytes {
    ulid::Ulid::new().to_bytes()
}
