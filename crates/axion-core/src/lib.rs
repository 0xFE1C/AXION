//! AXION Pure Domain Core & Hexagonal Ports (ADR-0002 Stage 1).
//!
//! # Architectural Law (Constitution Article II.1, II.3, II.6; ADR-0002)
//! `axion-core` MUST NEVER depend on `slint`, `redb`, `tokio`, `reqwest`, or any adapter crate
//! (`axion-storage`, `axion-providers`, `axion-codegraph`, `axion-runtime-*`, `axion-services`,
//! `axion-ui`). It contains strictly pure domain types, deterministic policies, IPC command
//! models, and hexagonal port traits implemented by adapters.

pub mod composer;
pub mod ipc;
pub mod permissions;
pub mod ports;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Canonical 128-bit ULID key bytes (big-endian, lexicographically time-ordered).
pub type IdBytes = [u8; 16];

/// Canonical 256-bit `blake3` content hash bytes.
pub type Hash32 = [u8; 32];

/// Monotonic Unix timestamp in milliseconds (UTC).
pub type TimestampMs = i64;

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

    /// Adapter port error preserving the canonical `AXION_ERR_*` identifier without
    /// coupling `axion-core` to any concrete adapter crate.
    #[error("{code}: {message}")]
    Adapter { code: &'static str, message: String },
}

impl CoreError {
    /// Constructs a typed adapter port error with a canonical `AXION_ERR_*` code.
    #[must_use]
    pub fn adapter(code: &'static str, message: impl Into<String>) -> Self {
        Self::Adapter {
            code,
            message: message.into(),
        }
    }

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
            Self::Adapter { code, .. } => code,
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

/// Appearance palette mode (8 curated themes + OS-following System Sync).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    ObsidianDark,
    Light,
    System,
    /// Cool slate-blue dark palette (frost cyan accent).
    NordFrost,
    /// Deep violet dark palette (lavender accent).
    AuroraViolet,
    /// Near-black green terminal dark palette (emerald accent).
    EmeraldTerminal,
    /// Warm charcoal dark palette (ember orange accent).
    EmberDusk,
    /// Warm cream light palette (amber accent).
    PaperSand,
    /// Soft blush light palette (rose accent).
    SakuraRose,
}

/// Core-enforced capability tier (`domain-types.md` Section 4, `INV-010`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionTier {
    ReadOnly,
    WorkspaceWrite,
    ScopedRuntime,
    FullAccessAutonomous,
}

/// Session execution orchestration mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionMode {
    Standard,
    AgentTeam,
    Autonomous,
}

/// Model reasoning-effort setting passed to capable provider adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReasoningEffort {
    Off,
    Low,
    Medium,
    High,
    Max,
}

/// Resolution status for human-in-the-loop (HITL) approval queue entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalStatus {
    Pending,
    ApprovedOnce,
    ApprovedForSession,
    Rejected,
    Expired,
}
