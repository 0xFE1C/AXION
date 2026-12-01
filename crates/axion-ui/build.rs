use image::imageops::FilterType;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| String::from(".")));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.clone());

    let ui_dir = workspace_root.join("ui");
    let assets_dir = workspace_root.join("assets");
    let translations_dir = manifest_dir.join("translations");
    let app_slint = ui_dir.join("app.slint");

    println!("cargo:rerun-if-changed={}", ui_dir.display());
    println!("cargo:rerun-if-changed={}", assets_dir.display());
    println!("cargo:rerun-if-changed={}", translations_dir.display());

    // Derive packaging icons into target/icons/ strictly read-only from immutable logo.webp (INV-020).
    let logo_source = assets_dir.join("branding").join("logo.webp");
    let target_icons_dir = workspace_root.join("target").join("icons");
    if logo_source.is_file() {
        derive_bundle_icons(&logo_source, &target_icons_dir);
    }

    let config = slint_build::CompilerConfiguration::new()
        .with_include_paths(vec![ui_dir, assets_dir])
        .with_bundled_translations(translations_dir)
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);

    if let Err(err) = slint_build::compile_with_config(&app_slint, config) {
        panic!(
            "slint-build failed compiling {}: {err}",
            app_slint.display()
        );
    }
}

fn derive_bundle_icons(logo_source: &Path, out_dir: &Path) {
    let png_path = out_dir.join("icon.png");
    let ico_path = out_dir.join("icon.ico");
    let icns_path = out_dir.join("icon.icns");

    if png_path.is_file() && ico_path.is_file() && icns_path.is_file() {
        return;
    }

    let Ok(()) = fs::create_dir_all(out_dir) else {
        return;
    };
    let Ok(img) = image::open(logo_source) else {
        return;
    };
    let resized = img.resize_exact(256, 256, FilterType::Lanczos3);

    let mut png_bytes = Vec::new();
    if resized
        .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
        .is_err()
    {
        return;
    }

    // 1. Linux / freedesktop PNG icon.
    let _ = fs::write(&png_path, &png_bytes);

    // 2. Windows ICO container wrapping 256x256 PNG (width/height = 0 encodes 256 per ICO spec).
    let png_len = u32::try_from(png_bytes.len()).unwrap_or(0);
    let mut ico = Vec::with_capacity(22 + png_bytes.len());
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    ico.extend_from_slice(&1u16.to_le_bytes()); // count = 1
    ico.push(0); // width = 256
    ico.push(0); // height = 256
    ico.push(0); // color count
    ico.push(0); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // color planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    ico.extend_from_slice(&png_len.to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes()); // image data offset
    ico.extend_from_slice(&png_bytes);
    let _ = fs::write(&ico_path, &ico);

    // 3. macOS Apple ICNS container (`icns` header + `ic08` 256x256 PNG chunk).
    let chunk_len = u32::try_from(8 + png_bytes.len()).unwrap_or(8);
    let total_len = chunk_len.saturating_add(8);
    let mut icns = Vec::with_capacity(usize::try_from(total_len).unwrap_or(16));
    icns.extend_from_slice(b"icns");
    icns.extend_from_slice(&total_len.to_be_bytes());
    icns.extend_from_slice(b"ic08");
    icns.extend_from_slice(&chunk_len.to_be_bytes());
    icns.extend_from_slice(&png_bytes);
    let _ = fs::write(&icns_path, &icns);
}
