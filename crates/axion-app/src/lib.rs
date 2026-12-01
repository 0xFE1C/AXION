//! AXION native desktop composition root & binary shell (ADR-0002 Stage 1).
//!
//! Presentation views, theme tokens, assets, and bundled translations live in [`axion_ui`];
//! pure domain models and hexagonal ports live in [`axion_core`]; adapter-wired services live in
//! [`axion_services`]. `axion-app` wires them together over bounded async channels and
//! `slint::invoke_from_event_loop`.

pub mod boot_bridge;

pub use axion_ui::*;
