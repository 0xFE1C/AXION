//! AXION Application Services & Adapter Orchestration (ADR-0002 Stage 1).
//!
//! Transitional crate holding adapter-wired application services (boot stepper, onboarding,
//! settings, context virtualization, durable DAG runner, Git worktrees, agent teams, MCP client,
//! extensions/hooks, and automations) extracted out of `axion-core` so `axion-core` remains 100%
//! pure domain & ports with zero `slint`, `redb`, or adapter dependencies.
//!
//! Per ADR-0002, later milestones split these services incrementally into dedicated crates
//! (`axion-agent`, `axion-tools`, `axion-mcp`, `axion-skills`, `axion-automation`) when each
//! owning feature starts.

pub mod acp;
pub mod agent;
pub mod automation_engine;
pub mod automations;
pub mod boot;
pub mod chat;
pub mod checkpoints;
pub mod context;
pub mod dag;
pub mod degradation;
pub mod extensions;
pub mod ipc;
pub mod killswitch;
pub mod mcp;
pub mod onboarding;
pub mod release;
pub mod sandbox;
pub mod settings;
pub mod skills_marketplace;
pub mod team_orchestrator;
pub mod teams;
pub mod tools;
pub mod voice;
pub mod worktree;

pub use axion_core::{AppRoute, permissions};
use thiserror::Error;

/// Canonical typed errors emitted by adapter-wired application services, mapped to `AXION_ERR_*`.
#[derive(Debug, Error)]
pub enum ServiceError {
    /// Propagated pure domain error from `axion-core`.
    #[error(transparent)]
    Core(#[from] axion_core::CoreError),

    /// Boot watchdog exceeded hard timeout (`AXION_ERR_BOOT_TIMEOUT`).
    #[error("boot sequence timed out: {0}")]
    BootTimeout(String),

    /// Background parallel compactor failed (`AXION_ERR_COMPACTION_FAILED`).
    #[error("context compaction failed: {0}")]
    CompactionFailed(String),

    /// Execution DAG contains a cycle (`AXION_ERR_DAG_CYCLE`, `INV-006`).
    #[error("execution DAG cycle detected: {0}")]
    DagCycle(String),

    /// Git worktree merge conflict (`AXION_ERR_WORKTREE_CONFLICT`).
    #[error("git worktree merge conflict: {0}")]
    WorktreeConflict(String),

    /// Tool action denied by `PermissionTier` (`AXION_ERR_PERMISSION_DENIED`, `INV-010`).
    #[error("permission denied: {0}")]
    PermissionDenied(String),

    /// Adversarial critique rounds exhausted (`AXION_ERR_CRITIQUE_EXHAUSTED`, `INV-007`).
    #[error("adversarial critique rounds exhausted: {0}")]
    CritiqueExhausted(String),

    /// MCP server transport error (`AXION_ERR_MCP_TRANSPORT`).
    #[error("MCP transport error: {0}")]
    McpTransport(String),

    /// Lifecycle hook blocked action (`AXION_ERR_HOOK_DENIED`, `INV-011`).
    #[error("lifecycle hook denied execution: {0}")]
    HookDenied(String),

    /// Sandbox confinement or egress allowlist blocked an escape attempt (`AXION_ERR_SANDBOX_BLOCKED`).
    #[error("sandbox blocked action: {0}")]
    SandboxBlocked(String),

    /// Operation cancelled by user or emergency kill switch (`AXION_ERR_CANCELLED`).
    #[error("operation cancelled: {0}")]
    Cancelled(String),

    /// Agent runtime exceeded step, token, cost, or time budget (`AXION_ERR_BUDGET_EXCEEDED`).
    #[error("agent budget exceeded: {0}")]
    BudgetExceeded(String),

    /// Propagated `axion-storage` error.
    #[error(transparent)]
    Storage(#[from] axion_storage::StorageError),

    /// Propagated `axion-providers` error.
    #[error(transparent)]
    Provider(#[from] axion_providers::ProviderError),

    /// Propagated `axion-codegraph` error.
    #[error(transparent)]
    CodeGraph(#[from] axion_codegraph::CodeGraphError),

    /// Propagated `axion-runtime-browser` error.
    #[error(transparent)]
    Browser(#[from] axion_runtime_browser::BrowserError),

    /// Propagated `axion-runtime-mobile` error.
    #[error(transparent)]
    Mobile(#[from] axion_runtime_mobile::MobileError),

    /// Propagated `axion-runtime-desktop` error.
    #[error(transparent)]
    Desktop(#[from] axion_runtime_desktop::DesktopError),

    /// Propagated `axion-runtime-office` error.
    #[error(transparent)]
    Office(#[from] axion_runtime_office::OfficeError),

    /// Propagated local-first voice input error (`Feature 019`).
    #[error(transparent)]
    Voice(#[from] voice::VoiceError),

    /// Propagated packaging, signed update, SBOM, telemetry, or crash reporter error (`Feature 020`).
    #[error(transparent)]
    Release(#[from] release::ReleaseError),
}

impl ServiceError {
    /// Returns the canonical `AXION_ERR_*` identifier defined in `domain-types.md`.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Core(err) => err.code(),
            Self::BootTimeout(_) => "AXION_ERR_BOOT_TIMEOUT",
            Self::CompactionFailed(_) => "AXION_ERR_COMPACTION_FAILED",
            Self::DagCycle(_) => "AXION_ERR_DAG_CYCLE",
            Self::WorktreeConflict(_) => "AXION_ERR_WORKTREE_CONFLICT",
            Self::PermissionDenied(_) => "AXION_ERR_PERMISSION_DENIED",
            Self::CritiqueExhausted(_) => "AXION_ERR_CRITIQUE_EXHAUSTED",
            Self::McpTransport(_) => "AXION_ERR_MCP_TRANSPORT",
            Self::HookDenied(_) => "AXION_ERR_HOOK_DENIED",
            Self::SandboxBlocked(_) => "AXION_ERR_SANDBOX_BLOCKED",
            Self::Cancelled(_) => "AXION_ERR_CANCELLED",
            Self::BudgetExceeded(_) => "AXION_ERR_BUDGET_EXCEEDED",
            Self::Storage(err) => err.code(),
            Self::Provider(err) => err.code(),
            Self::CodeGraph(err) => err.code(),
            Self::Browser(err) => err.code(),
            Self::Mobile(err) => err.code(),
            Self::Desktop(err) => err.code(),
            Self::Office(err) => err.code(),
            Self::Voice(err) => err.code(),
            Self::Release(err) => err.code(),
        }
    }
}
