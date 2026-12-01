//! AXION Hyper-Harness Core Engine.
//!
//! Orchestrates 4-tier OS-style context virtualization, automatic parallel compaction,
//! durable execution DAGs with `redb::Savepoint` recovery, Git worktree isolation,
//! Peer-to-Peer Agent Teams + Shared Blackboard, and extensibility (MCP/Skills/Hooks/Automations).
//!
//! # Architectural Law
//! `axion-core` MUST NEVER depend on `slint`. All UI communication flows through typed
//! bounded channels (`UiCommand` -> `axion-core`, `CoreEvent` -> `axion-app`).

pub mod automations;
pub mod boot;
pub mod context;
pub mod dag;
pub mod extensions;
pub mod ipc;
pub mod mcp;
pub mod onboarding;
pub mod permissions;
pub mod settings;
pub mod teams;
pub mod worktree;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Canonical typed errors emitted by `axion-core`, mapped to `AXION_ERR_*`.
#[derive(Debug, Error)]
pub enum CoreError {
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
}

impl CoreError {
    /// Returns the canonical `AXION_ERR_*` identifier defined in `domain-types.md`.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::BootTimeout(_) => "AXION_ERR_BOOT_TIMEOUT",
            Self::CompactionFailed(_) => "AXION_ERR_COMPACTION_FAILED",
            Self::DagCycle(_) => "AXION_ERR_DAG_CYCLE",
            Self::WorktreeConflict(_) => "AXION_ERR_WORKTREE_CONFLICT",
            Self::PermissionDenied(_) => "AXION_ERR_PERMISSION_DENIED",
            Self::CritiqueExhausted(_) => "AXION_ERR_CRITIQUE_EXHAUSTED",
            Self::McpTransport(_) => "AXION_ERR_MCP_TRANSPORT",
            Self::HookDenied(_) => "AXION_ERR_HOOK_DENIED",
            Self::Storage(err) => err.code(),
            Self::Provider(err) => err.code(),
            Self::CodeGraph(err) => err.code(),
            Self::Browser(err) => err.code(),
            Self::Mobile(err) => err.code(),
            Self::Desktop(err) => err.code(),
            Self::Office(err) => err.code(),
        }
    }
}

/// Top-level UI route machine (`domain-types.md` Section 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppRoute {
    /// Frameless splash boot screen.
    Splash,
    /// 5-step first-run onboarding flow.
    Onboarding,
    /// Empty/new-session home canvas.
    Home,
    /// Active split-pane thread + runtime viewport workbench.
    Workbench,
    /// Autonomous background teams & HITL approval mission control.
    MissionControl,
    /// Two-column application & model settings.
    Settings,
}
