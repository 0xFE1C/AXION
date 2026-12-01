//! Asset loader decoding WebP branding, generated obsidian backgrounds, and specialist avatars
//! cleanly into GPU-ready `slint::Image` buffers without mutating immutable branding files (`INV-020`).

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::path::{Path, PathBuf};

/// Resolves the canonical repository/runtime `assets/` directory.
#[must_use]
pub fn resolve_assets_root() -> PathBuf {
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let candidate = PathBuf::from(manifest_dir).join("../..").join("assets");
        if candidate.is_dir() {
            return candidate;
        }
    }
    PathBuf::from("assets")
}

/// Decodes a WebP/PNG raster asset into a Slint `Image` backed by `SharedPixelBuffer<Rgba8Pixel>`.
pub fn load_raster_image(path: &Path) -> Result<Image, String> {
    let decoded = image::open(path)
        .map_err(|err| format!("failed to decode {}: {err}", path.display()))?
        .to_rgba8();
    let (width, height) = decoded.dimensions();
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(decoded.as_raw(), width, height);
    Ok(Image::from_rgba8(buffer))
}

/// Decodes all branding and generated raster assets and binds them onto `BrandMedia`.
pub fn hydrate_brand_media(
    brand: &crate::BrandMedia<'_>,
    assets_root: &Path,
) -> Result<(), String> {
    brand.set_logo_full(load_raster_image(&assets_root.join("branding/logo.webp"))?);
    brand.set_logo_nobg(load_raster_image(
        &assets_root.join("branding/logo_nobg.webp"),
    )?);
    brand.set_splash_bg(load_raster_image(
        &assets_root.join("images/splash-bg.webp"),
    )?);
    brand.set_onboarding_bg(load_raster_image(
        &assets_root.join("images/onboarding-bg.webp"),
    )?);
    brand.set_avatar_architect(load_raster_image(
        &assets_root.join("images/avatars/agent-architect.webp"),
    )?);
    brand.set_avatar_implementer(load_raster_image(
        &assets_root.join("images/avatars/agent-implementer.webp"),
    )?);
    brand.set_avatar_spec_auditor(load_raster_image(
        &assets_root.join("images/avatars/agent-spec-auditor.webp"),
    )?);
    brand.set_avatar_qa_verifier(load_raster_image(
        &assets_root.join("images/avatars/agent-qa-verifier.webp"),
    )?);
    brand.set_avatar_office_specialist(load_raster_image(
        &assets_root.join("images/avatars/agent-office-specialist.webp"),
    )?);
    brand.set_avatar_researcher(load_raster_image(
        &assets_root.join("images/avatars/agent-researcher.webp"),
    )?);
    Ok(())
}
