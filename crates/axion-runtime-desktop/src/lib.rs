//! AXION Desktop App Control & Automated UI Testing runtime (`ADR-008`).
//!
//! Primary inspection uses native OS Accessibility Trees (Windows UIA, macOS `AXUIElement`,
//! Linux `AT-SPI2`) with high-DPI VLM grounding fallback, mandatory target-window scoping,
//! and an OS-level hardware emergency kill-switch (`INV-017`, `INV-018`).

pub mod a11y;
pub mod safety;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Safety finite-state machine governing OS input dispatch (`domain-types.md` Section 2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesktopSafetyState {
    /// No target window scoped; OS input injection strictly refused.
    Disarmed,
    /// Scoped to an approved window or isolated virtual display with armed kill-switch.
    ArmedScoped,
    /// Emergency kill-switch triggered; hard-blocked until user resets.
    KillSwitchTripped,
}

/// Canonical errors emitted by `axion-runtime-desktop`.
#[derive(Debug, Error)]
pub enum DesktopError {
    /// OS Accessibility permission denied (`AXION_ERR_DESKTOP_A11Y_PERM`).
    #[error("desktop accessibility permission denied: {0}")]
    AccessibilityPermission(String),

    /// Input attempted without locked window scope (`AXION_ERR_DESKTOP_UNSCOPED`).
    #[error("desktop control unscoped: {0}")]
    Unscoped(String),

    /// Hardware kill-switch failed to register (`AXION_ERR_DESKTOP_KILLSWITCH_UNARMED`).
    #[error("hardware kill-switch not armed: {0}")]
    KillSwitchUnarmed(String),

    /// Emergency kill-switch triggered (`AXION_ERR_DESKTOP_KILLSWITCH_TRIPPED`).
    #[error("hardware emergency kill-switch tripped: {0}")]
    KillSwitchTripped(String),

    /// Storage error propagated from `axion-storage`.
    #[error(transparent)]
    Storage(#[from] axion_storage::StorageError),
}

impl DesktopError {
    /// Returns the canonical `AXION_ERR_*` code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::AccessibilityPermission(_) => "AXION_ERR_DESKTOP_A11Y_PERM",
            Self::Unscoped(_) => "AXION_ERR_DESKTOP_UNSCOPED",
            Self::KillSwitchUnarmed(_) => "AXION_ERR_DESKTOP_KILLSWITCH_UNARMED",
            Self::KillSwitchTripped(_) => "AXION_ERR_DESKTOP_KILLSWITCH_TRIPPED",
            Self::Storage(err) => err.code(),
        }
    }
}
