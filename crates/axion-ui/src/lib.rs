//! AXION Native Slint Presentation Crate (ADR-0002 Stage 1).
//!
//! Owns the compiled Slint views, theme tokens, bundled gettext translations, raster asset
//! loaders, and pure appearance bindings. Depends ONLY on `axion-core`, `slint`, and `image`
//! — never on `redb`, `axion-storage`, `axion-providers`, `tokio`, or runtime adapters.

pub mod appearance;
pub mod assets;

use axion_core::AppRoute;

slint::include_modules!();

/// Returns the initial application route executed on cold/warm startup.
#[must_use]
pub const fn initial_route() -> AppRoute {
    AppRoute::Splash
}

/// Returns the canonical window title.
#[must_use]
pub const fn default_app_title() -> &'static str {
    "AXION"
}
