//! AXION Embedded Browser Runtime (`Feature 010`, `ADR-0010`, Issue `#3`).
//!
//! Primary backend is managed Chromium driven over Chrome DevTools Protocol (`ChromiumCdp`)
//! with automatic installed-browser fallback (`REQ-010-08`), workspace-isolated profiles
//! (`NFR-010-03`), RFC 6455 WebSocket CDP client (`ws_cdp`), 720p screencast & input/IME
//! forwarding, 5-viewport responsive screenshot matrix (`responsive`), flow recording/replay
//! with blind credential injection (`flows`), local dev-server detection (`devserver`),
//! and Click-to-Edit element picker (`picker`).
//!
//! Per `ADR-0026`, this crate strictly serves user web-app development and QA — never
//! provider account capture or cookie/storageState extraction.

pub mod cdp;
pub mod compositor;
pub mod devserver;
pub mod flows;
pub mod manager;
pub mod picker;
pub mod responsive;
pub mod ws_cdp;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Active browser compositing/control backend (`ADR-0010`, resolving Issue `#3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserBackend {
    /// Primary (`ADR-0010`): Managed or fallback Chromium controlled over CDP with screencast streaming.
    ChromiumCdp,
    /// Fallback without CDP tools: native OS child WebView synchronized via `raw-window-handle`.
    WryChild,
    /// Offscreen RGBA frame texture fallback (Wayland / headless / modal-safe overlay).
    CefOsr,
}

/// Canonical errors emitted by `axion-runtime-browser`.
#[derive(Debug, Error)]
pub enum BrowserError {
    /// Managed Chromium download/launch consent not yet granted (`REQ-010-01`).
    #[error("managed Chromium consent required before download or launch: {0}")]
    ConsentRequired(String),

    /// Neither managed Chromium nor an installed Chrome/Edge/Chromium binary was found (`REQ-010-08`).
    #[error("no Chromium-family browser available: {0}")]
    BrowserUnavailable(String),

    /// Native child compositing failed (`AXION_ERR_BROWSER_COMPOSITE`).
    #[error("browser compositing failed: {0}")]
    Composite(String),

    /// Chrome DevTools Protocol session detached or transport error (`AXION_ERR_BROWSER_CDP_DETACHED`).
    #[error("CDP session detached: {0}")]
    CdpDetached(String),

    /// Requested CDP domain/method is unsupported by the target browser (`REQ-010-02` §8).
    #[error("CDP domain unavailable: {0}")]
    CdpDomainUnavailable(String),

    /// Action blocked by workspace permission policy, domain allowlist, or user takeover (`REQ-010-05`).
    #[error("browser action denied by safety policy: {0}")]
    PermissionDenied(String),

    /// Recorded flow replay failed after retries (`REQ-010-04`).
    #[error("browser flow replay failed: {0}")]
    FlowReplayFailed(String),

    /// Production bundle lacked dev source maps (`AXION_ERR_PICKER_SOURCEMAP_MISS`).
    #[error("source map resolution unavailable: {0}")]
    SourceMapMiss(String),

    /// Storage error propagated from `axion-storage`.
    #[error(transparent)]
    Storage(#[from] axion_storage::StorageError),
}

impl BrowserError {
    /// Returns the canonical `AXION_ERR_*` code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ConsentRequired(_) => "AXION_ERR_BROWSER_CONSENT_REQUIRED",
            Self::BrowserUnavailable(_) => "AXION_ERR_BROWSER_UNAVAILABLE",
            Self::Composite(_) => "AXION_ERR_BROWSER_COMPOSITE",
            Self::CdpDetached(_) => "AXION_ERR_BROWSER_CDP_DETACHED",
            Self::CdpDomainUnavailable(_) => "AXION_ERR_BROWSER_CDP_DOMAIN_UNAVAILABLE",
            Self::PermissionDenied(_) => "AXION_ERR_BROWSER_PERMISSION_DENIED",
            Self::FlowReplayFailed(_) => "AXION_ERR_BROWSER_FLOW_FAILED",
            Self::SourceMapMiss(_) => "AXION_ERR_PICKER_SOURCEMAP_MISS",
            Self::Storage(err) => err.code(),
        }
    }
}
