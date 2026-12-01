//! AXION native Slint desktop presentation shell.
//!
//! Contains ZERO business logic (`AGENTS.md` Section 2). Bridges Slint UI bindings
//! to `axion-core` over bounded async channels and `slint::invoke_from_event_loop`.

pub mod appearance;
pub mod assets;
pub mod boot_bridge;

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
