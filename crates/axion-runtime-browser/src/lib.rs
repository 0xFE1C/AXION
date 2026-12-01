//! AXION embedded Browser runtime (`wry` child window / Wayland-CEF offscreen fallback),
//! Chrome DevTools Protocol (CDP) bridge, and Click-to-Edit Visual Element Picker.

pub mod cdp;
pub mod compositor;
pub mod picker;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Active compositing backend selected for embedding inside Slint (`ADR-002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserBackend {
    /// Native OS child WebView synchronized via `raw-window-handle`.
    WryChild,
    /// Offscreen Chromium/CEF GPU texture streaming (Wayland & modal-safe overlay fallback).
    CefOsr,
}

/// Canonical errors emitted by `axion-runtime-browser`.
#[derive(Debug, Error)]
pub enum BrowserError {
    /// Native child compositing failed (`AXION_ERR_BROWSER_COMPOSITE`).
    #[error("browser compositing failed: {0}")]
    Composite(String),

    /// Chrome DevTools Protocol session detached (`AXION_ERR_BROWSER_CDP_DETACHED`).
    #[error("CDP session detached: {0}")]
    CdpDetached(String),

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
            Self::Composite(_) => "AXION_ERR_BROWSER_COMPOSITE",
            Self::CdpDetached(_) => "AXION_ERR_BROWSER_CDP_DETACHED",
            Self::SourceMapMiss(_) => "AXION_ERR_PICKER_SOURCEMAP_MISS",
            Self::Storage(err) => err.code(),
        }
    }
}
