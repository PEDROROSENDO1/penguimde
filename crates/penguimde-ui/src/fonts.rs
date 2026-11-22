use iced::Font;
use iced::font::{Family, Weight};
use penguimde_core::theme::{FontPreset, ThemeTokens};

pub const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
pub const GEIST_REGULAR: &[u8] = include_bytes!("../assets/fonts/Geist-Regular.ttf");
pub const GEIST_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Geist-SemiBold.ttf");

/// Bundled font binaries to register with Iced when switching presets live (e.g. Settings).
pub const BUNDLED_FONTS: [&[u8]; 4] = [
    INTER_REGULAR,
    INTER_SEMIBOLD,
    GEIST_REGULAR,
    GEIST_SEMIBOLD,
];

/// Returns only the Regular + Semibold font binaries for the active theme font family,
/// avoiding unnecessary `fontdb` memory and glyph atlas overhead in runtime apps.
pub fn active_fonts(tokens: &ThemeTokens) -> &'static [&'static [u8]] {
    match tokens.typography.font {
        FontPreset::Inter => &[INTER_REGULAR, INTER_SEMIBOLD],
        FontPreset::Geist => &[GEIST_REGULAR, GEIST_SEMIBOLD],
        FontPreset::AdwaitaSans => &[],
    }
}

pub fn font_for(preset: FontPreset, weight: Weight) -> Font {
    Font {
        family: Family::Name(preset.family_name()),
        weight,
        ..Font::DEFAULT
    }
}

pub fn ui_font(tokens: &ThemeTokens) -> Font {
    font_for(tokens.typography.font, Weight::Normal)
}

pub fn bold_font(tokens: &ThemeTokens) -> Font {
    font_for(tokens.typography.font, Weight::Semibold)
}
