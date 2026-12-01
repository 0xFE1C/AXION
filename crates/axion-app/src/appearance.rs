//! Appearance palette mapping (9 native themes) and real-time bundled UI localization (`@tr`).

use crate::Theme;
use axion_storage::schema::ThemeMode;

/// Converts a persisted [`ThemeMode`] into its canonical UI/API string identifier.
#[must_use]
pub const fn theme_mode_to_id(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::ObsidianDark => "obsidian_dark",
        ThemeMode::Light => "light",
        ThemeMode::System => "system",
        ThemeMode::NordFrost => "nord_frost",
        ThemeMode::AuroraViolet => "aurora_violet",
        ThemeMode::EmeraldTerminal => "emerald_terminal",
        ThemeMode::EmberDusk => "ember_dusk",
        ThemeMode::PaperSand => "paper_sand",
        ThemeMode::SakuraRose => "sakura_rose",
    }
}

/// Parses a UI/API appearance identifier into [`ThemeMode`], defaulting to [`ThemeMode::ObsidianDark`].
#[must_use]
pub fn theme_id_to_mode(id: &str) -> ThemeMode {
    match id.trim() {
        "light" => ThemeMode::Light,
        "system" => ThemeMode::System,
        "nord_frost" => ThemeMode::NordFrost,
        "aurora_violet" => ThemeMode::AuroraViolet,
        "emerald_terminal" => ThemeMode::EmeraldTerminal,
        "ember_dusk" => ThemeMode::EmberDusk,
        "paper_sand" => ThemeMode::PaperSand,
        "sakura_rose" => ThemeMode::SakuraRose,
        _ => ThemeMode::ObsidianDark,
    }
}

/// Maps a [`ThemeMode`] onto `(follow_system, palette_index)` matching `ui/theme.slint`.
#[must_use]
pub const fn theme_mode_to_palette_binding(mode: ThemeMode) -> (bool, i32) {
    match mode {
        ThemeMode::ObsidianDark => (false, 0),
        ThemeMode::Light => (false, 1),
        ThemeMode::System => (true, 0),
        ThemeMode::NordFrost => (false, 2),
        ThemeMode::AuroraViolet => (false, 3),
        ThemeMode::EmeraldTerminal => (false, 4),
        ThemeMode::EmberDusk => (false, 5),
        ThemeMode::PaperSand => (false, 6),
        ThemeMode::SakuraRose => (false, 7),
    }
}

/// Applies [`ThemeMode`] directly to the live Slint `Theme` global (triggers 320ms color cross-fade).
pub fn apply_theme_mode(theme: &Theme<'_>, mode: ThemeMode) {
    let (follow_system, idx) = theme_mode_to_palette_binding(mode);
    theme.set_follow_system(follow_system);
    if !follow_system {
        theme.set_palette_index(idx);
    }
}

/// Applies a theme identifier string to `Theme` and returns the resolved [`ThemeMode`].
pub fn apply_theme_id(theme: &Theme<'_>, id: &str) -> ThemeMode {
    let mode = theme_id_to_mode(id);
    apply_theme_mode(theme, mode);
    mode
}

/// Interface languages with a bundled gettext catalog, in picker order (`04-uiux.md` §1.4).
///
/// `""` is the built-in English source catalog; every other value matches a directory under
/// `crates/axion-app/translations/<id>/LC_MESSAGES/axion-app.po`.
pub const UI_LANGUAGES: [&str; 12] = [
    "", "id", "ja", "zh-CN", "zh-TW", "ko", "es", "fr", "de", "pt-BR", "ru", "ar",
];

/// Normalizes any persisted or platform locale string onto a bundled catalog identifier.
///
/// Accepts BCP-47 tags, POSIX locale strings, and bare base codes (`"pt_BR"`, `"zh-hant-tw"`,
/// `"ES-mx"`, `"ar-EG"`), maps Chinese to Simplified (`zh-CN`) or Traditional (`zh-TW`) by
/// script/region, maps every Portuguese variant onto the `pt-BR` catalog, and falls back to the
/// English source catalog (`""`) for unknown locales.
#[must_use]
pub fn normalize_ui_language(lang: &str) -> &'static str {
    let lowered = lang.trim().to_ascii_lowercase().replace('_', "-");
    if lowered.is_empty() {
        return "";
    }
    let base = lowered.split('-').next().unwrap_or("");
    match base {
        "id" => "id",
        "ja" => "ja",
        "ko" => "ko",
        "es" => "es",
        "fr" => "fr",
        "de" => "de",
        "ru" => "ru",
        "ar" => "ar",
        "pt" => "pt-BR",
        "zh" => {
            let traditional = lowered.contains("hant")
                || lowered.contains("-tw")
                || lowered.contains("-hk")
                || lowered.contains("-mo");
            if traditional { "zh-TW" } else { "zh-CN" }
        }
        _ => "",
    }
}

/// Switches the active Slint bundled translation catalog in real time.
///
/// Supports the 12 catalogs listed in [`UI_LANGUAGES`]. Must be called on the Slint UI thread
/// after at least one Slint component exists. Every active `@tr(...)` binding re-evaluates
/// immediately without recreating windows.
pub fn apply_ui_language(lang: &str) -> Result<(), slint::SelectBundledTranslationError> {
    slint::select_bundled_translation(normalize_ui_language(lang))
}
