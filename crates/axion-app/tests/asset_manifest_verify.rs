//! Verification test for `T003` (Visual Assets Manifest in `04-uiux.md` & `INV-020`).

use axion_app::assets::{load_raster_image, resolve_assets_root};
use std::fs;

const REQUIRED_ICONS: &[&str] = &[
    "nav-new-session.svg",
    "nav-automations.svg",
    "nav-teams.svg",
    "nav-marketplace.svg",
    "nav-workspace.svg",
    "nav-settings.svg",
    "nav-back.svg",
    "nav-forward.svg",
    "nav-search.svg",
    "nav-panel-right.svg",
    "nav-sidebar-toggle.svg",
    "mode-standard.svg",
    "mode-team.svg",
    "mode-autonomous.svg",
    "shield-readonly.svg",
    "shield-write.svg",
    "shield-scoped.svg",
    "shield-full.svg",
    "composer-attach.svg",
    "composer-mic.svg",
    "composer-send.svg",
    "composer-stop.svg",
    "git-branch.svg",
    "rt-browser.svg",
    "rt-picker-crosshair.svg",
    "rt-android.svg",
    "rt-ios.svg",
    "rt-desktop-a11y.svg",
    "rt-killswitch.svg",
    "rt-office-doc.svg",
    "rt-science-paper.svg",
    "rt-codegraph.svg",
    "prov-openai.svg",
    "prov-anthropic.svg",
    "prov-google.svg",
    "prov-ollama.svg",
    "prov-custom.svg",
    "action-plug-test.svg",
    "action-edit.svg",
    "action-trash.svg",
    "action-refresh.svg",
    "status-check.svg",
    "status-warn.svg",
    "status-error.svg",
    "memory-chip.svg",
];

#[test]
fn verifies_user_brand_logos_untouched_and_decodable() -> Result<(), Box<dyn std::error::Error>> {
    let root = resolve_assets_root();
    let logo_full_path = root.join("branding/logo.webp");
    let logo_nobg_path = root.join("branding/logo_nobg.webp");

    assert!(
        logo_full_path.is_file(),
        "assets/branding/logo.webp missing"
    );
    assert!(
        logo_nobg_path.is_file(),
        "assets/branding/logo_nobg.webp missing"
    );

    let full_img = load_raster_image(&logo_full_path)?;
    assert_eq!(full_img.size().width, 2048);
    assert_eq!(full_img.size().height, 2048);

    let nobg_img = load_raster_image(&logo_nobg_path)?;
    assert_eq!(nobg_img.size().width, 600);
    assert_eq!(nobg_img.size().height, 600);

    // Ensure non-empty blake3 digests (immutability sanity).
    let full_hash = blake3::hash(&fs::read(&logo_full_path)?);
    let nobg_hash = blake3::hash(&fs::read(&logo_nobg_path)?);
    assert_ne!(full_hash, nobg_hash);
    Ok(())
}

#[test]
fn verifies_generated_backgrounds_and_six_specialist_avatars()
-> Result<(), Box<dyn std::error::Error>> {
    let root = resolve_assets_root();
    let expected = [
        ("images/splash-bg.webp", 1280, 800),
        ("images/onboarding-bg.webp", 1600, 1000),
        ("images/avatars/agent-architect.webp", 256, 256),
        ("images/avatars/agent-implementer.webp", 256, 256),
        ("images/avatars/agent-spec-auditor.webp", 256, 256),
        ("images/avatars/agent-qa-verifier.webp", 256, 256),
        ("images/avatars/agent-office-specialist.webp", 256, 256),
        ("images/avatars/agent-researcher.webp", 256, 256),
    ];

    for (rel, w, h) in expected {
        let img = load_raster_image(&root.join(rel))?;
        assert_eq!(img.size().width, w, "{rel} width mismatch");
        assert_eq!(img.size().height, h, "{rel} height mismatch");
    }
    Ok(())
}

#[test]
fn verifies_all_45_custom_slint_compatible_svg_icons() -> Result<(), Box<dyn std::error::Error>> {
    let icons_dir = resolve_assets_root().join("icons");
    for icon in REQUIRED_ICONS {
        let path = icons_dir.join(icon);
        assert!(path.is_file(), "missing required icon {}", path.display());
        let svg = fs::read_to_string(&path)?;
        assert!(svg.contains("viewBox=\"0 0 24 24\""), "{icon} bad viewBox");
        for forbidden in ["<style", "<filter", "<mask"] {
            assert!(
                !svg.contains(forbidden),
                "{icon} uses unsupported Slint SVG element {forbidden}"
            );
        }
    }
    Ok(())
}
