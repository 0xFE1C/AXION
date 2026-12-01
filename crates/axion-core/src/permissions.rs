//! Core-side `PermissionTier` enforcement matrix (`domain-types.md` Section 4, `INV-010`).
//!
//! UI permission toggles are advisory only; every tool and runtime RPC MUST pass
//! [`evaluate_permission`] inside `axion-core` before execution.

use axion_storage::schema::PermissionTier;

/// Tool / runtime action categories enforced at the core boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionCategory {
    ReadWorkspace,
    WriteWorkspace,
    ReadShell,
    BuildTestShell,
    DestructiveShell,
    BrowserInspect,
    BrowserMutate,
    MobileRuntime,
    DesktopInspect,
    DesktopInput,
    OfficeGenerate,
    ExternalMcpWrite,
}

/// Deterministic decision returned by [`evaluate_permission`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    /// Proceed directly (after creating required Savepoint / Worktree).
    Allow,
    /// Suspend DAG node in `AwaitingApproval` and enqueue HITL `ApprovalRecord`.
    Prompt,
    /// Hard-block with `AXION_ERR_PERMISSION_DENIED`.
    Deny,
}

/// Evaluates an [`ActionCategory`] against the active [`PermissionTier`] per `domain-types.md`.
#[must_use]
pub const fn evaluate_permission(
    tier: PermissionTier,
    action: ActionCategory,
) -> PermissionDecision {
    use ActionCategory as A;
    use PermissionDecision as D;
    use PermissionTier as T;

    match (tier, action) {
        // Always allowed across every tier (read-only observation).
        (_, A::ReadWorkspace | A::ReadShell | A::BrowserInspect | A::DesktopInspect) => D::Allow,

        // ReadOnly tier.
        (T::ReadOnly, A::BuildTestShell | A::OfficeGenerate) => D::Prompt,
        (T::ReadOnly, _) => D::Deny,

        // WorkspaceWrite tier.
        (T::WorkspaceWrite, A::WriteWorkspace | A::BuildTestShell | A::OfficeGenerate) => D::Allow,
        (
            T::WorkspaceWrite,
            A::DestructiveShell
            | A::BrowserMutate
            | A::MobileRuntime
            | A::DesktopInput
            | A::ExternalMcpWrite,
        ) => D::Prompt,

        // ScopedRuntime tier.
        (
            T::ScopedRuntime,
            A::WriteWorkspace
            | A::BuildTestShell
            | A::BrowserMutate
            | A::MobileRuntime
            | A::DesktopInput
            | A::OfficeGenerate,
        ) => D::Allow,
        (T::ScopedRuntime, A::DestructiveShell | A::ExternalMcpWrite) => D::Prompt,

        // FullAccessAutonomous tier (destructive shell still prompts unless explicitly allowlisted).
        (T::FullAccessAutonomous, A::DestructiveShell) => D::Prompt,
        (T::FullAccessAutonomous, _) => D::Allow,
    }
}
