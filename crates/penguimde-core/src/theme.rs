use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Centralized visual design tokens for PenguinDE (Shell + Apps),
/// persisted in `~/.config/penguimde/theme.ron`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ThemeTokens {
    pub name: String,
    pub accent_rgb: [u8; 3],
    pub text_rgb: [u8; 3],
    pub text_secondary_rgb: [u8; 3],
    pub text_muted_rgb: [u8; 3],
    pub surfaces: SurfaceTokens,
    pub radii: RadiusTokens,
    pub spacing: SpacingTokens,
    pub typography: TypographyTokens,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SurfaceTokens {
    pub window_bg_rgba: [u8; 4],
    pub panel_bg_rgba: [u8; 4],
    pub card_bg_rgba: [u8; 4],
    pub elevated_bg_rgba: [u8; 4],
    pub active_bg_rgba: [u8; 4],
    pub border_rgba: [u8; 4],
    pub border_hover_rgba: [u8; 4],
    pub hover_rgba: [u8; 4],
    pub danger_rgb: [u8; 3],
    pub success_rgb: [u8; 3],
    pub warning_rgb: [u8; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RadiusTokens {
    pub window: f32,
    pub panel: f32,
    pub card: f32,
    pub button: f32,
    pub pill: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SpacingTokens {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum FontPreset {
    #[default]
    Inter,
    AdwaitaSans,
    Geist,
}

impl FontPreset {
    pub const ALL: [Self; 3] = [Self::Inter, Self::AdwaitaSans, Self::Geist];

    pub fn label(self) -> &'static str {
        match self {
            Self::Inter => "Inter",
            Self::AdwaitaSans => "Adwaita Sans",
            Self::Geist => "Geist",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Inter => "Padrão estilo macOS — nítida, equilibrada e com números tabulares",
            Self::AdwaitaSans => "Fonte moderna do GNOME (baseada em Inter)",
            Self::Geist => "Minimalista e geométrica, inspirada na SF Pro",
        }
    }

    pub fn family_name(self) -> &'static str {
        match self {
            Self::Inter => "Inter",
            Self::AdwaitaSans => "Adwaita Sans",
            Self::Geist => "Geist",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TypographyTokens {
    pub font: FontPreset,
    pub size_sm: f32,
    pub size_md: f32,
    pub size_lg: f32,
    pub size_title: f32,
}

impl Default for ThemeTokens {
    fn default() -> Self {
        Self::preset_files_slate()
    }
}

impl Default for SurfaceTokens {
    fn default() -> Self {
        Self {
            // #0A0A0C ultra-dark base
            window_bg_rgba: [10, 10, 12, 255],
            // #141416 rgba(20, 20, 22, 0.92) for Dock, TopBar and primary panels
            panel_bg_rgba: [20, 20, 22, 235],
            // #1C1C1E solid for Elevated Cards, Popovers and Modals (100% opaque, no blur/translucency)
            card_bg_rgba: [28, 28, 30, 255],
            // #2C2C2E rgb(44, 44, 46) for Neutral Hover / Secondary Buttons / Selected Neutral
            elevated_bg_rgba: [44, 44, 46, 255],
            // #3A3A3C rgb(58, 58, 60) for Pressed / Active Neutral surface
            active_bg_rgba: [58, 58, 60, 255],
            // Hairline border 1px: rgba(255, 255, 255, 0.10)
            border_rgba: [255, 255, 255, 26],
            // Hover hairline border: rgba(255, 255, 255, 0.18)
            border_hover_rgba: [255, 255, 255, 46],
            // Hover surface: #2C2C2E
            hover_rgba: [44, 44, 46, 255],
            // Neutralized status colors to keep strictly monochrome + macOS blue
            danger_rgb: [58, 58, 60],
            success_rgb: [209, 209, 214],
            warning_rgb: [174, 174, 178],
        }
    }
}

impl Default for RadiusTokens {
    fn default() -> Self {
        Self {
            window: 12.0,
            panel: 20.0,
            card: 12.0,
            button: 8.0,
            pill: 999.0,
        }
    }
}

impl Default for SpacingTokens {
    fn default() -> Self {
        Self {
            xs: 4.0,
            sm: 8.0,
            md: 14.0,
            lg: 18.0,
            xl: 24.0,
        }
    }
}

impl Default for TypographyTokens {
    fn default() -> Self {
        Self {
            font: FontPreset::default(),
            size_sm: 12.0,
            size_md: 13.0,
            size_lg: 15.5,
            size_title: 20.0,
        }
    }
}

impl ThemeTokens {
    /// Default macOS Sequoia / Sonoma Minimalist Monochrome + Classic Blue (#007AFF) preset.
    pub fn preset_sequoia_monochrome() -> Self {
        Self {
            name: "macOS Sequoia Dark".to_string(),
            accent_rgb: [0, 122, 255],
            text_rgb: [255, 255, 255],
            text_secondary_rgb: [209, 209, 214],
            text_muted_rgb: [142, 142, 147],
            surfaces: SurfaceTokens::default(),
            radii: RadiusTokens::default(),
            spacing: SpacingTokens::default(),
            typography: TypographyTokens::default(),
        }
    }

    /// PenguinDE Files Slate theme — flat dark surfaces, cyan accent, tighter radii.
    pub fn preset_files_slate() -> Self {
        Self {
            name: "PenguinDE Files Slate".to_string(),
            accent_rgb: [74, 158, 255],
            text_rgb: [230, 234, 242],
            text_secondary_rgb: [179, 189, 205],
            text_muted_rgb: [76, 87, 99],
            surfaces: SurfaceTokens {
                window_bg_rgba: [22, 25, 26, 255],
                panel_bg_rgba: [22, 24, 29, 235],
                card_bg_rgba: [30, 32, 40, 255],
                elevated_bg_rgba: [47, 52, 64, 255],
                active_bg_rgba: [58, 58, 60, 255],
                border_rgba: [46, 51, 61, 26],
                border_hover_rgba: [46, 51, 61, 46],
                hover_rgba: [40, 44, 52, 255],
                danger_rgb: [58, 58, 60],
                success_rgb: [71, 125, 103],
                warning_rgb: [151, 121, 61],
            },
            radii: RadiusTokens {
                window: 6.0,
                panel: 6.0,
                card: 6.0,
                button: 6.0,
                pill: 999.0,
            },
            spacing: SpacingTokens {
                xs: 4.0,
                sm: 8.0,
                md: 14.0,
                lg: 18.0,
                xl: 24.0,
            },
            typography: TypographyTokens {
                font: FontPreset::Inter,
                size_sm: 12.0,
                size_md: 13.0,
                size_lg: 15.5,
                size_title: 20.0,
            },
        }
    }

    pub fn preset_sonoma_pitch() -> Self {
        Self {
            name: "macOS Pitch Black".to_string(),
            accent_rgb: [0, 122, 255],
            text_rgb: [255, 255, 255],
            text_secondary_rgb: [209, 209, 214],
            text_muted_rgb: [142, 142, 147],
            surfaces: SurfaceTokens {
                window_bg_rgba: [0, 0, 0, 255],
                panel_bg_rgba: [20, 20, 22, 240],
                card_bg_rgba: [28, 28, 30, 248],
                elevated_bg_rgba: [44, 44, 46, 255],
                active_bg_rgba: [58, 58, 60, 255],
                border_rgba: [255, 255, 255, 26],
                border_hover_rgba: [255, 255, 255, 46],
                hover_rgba: [44, 44, 46, 255],
                ..SurfaceTokens::default()
            },
            ..Self::preset_sequoia_monochrome()
        }
    }

    pub fn preset_graphite_studio() -> Self {
        Self {
            name: "macOS Graphite".to_string(),
            accent_rgb: [0, 122, 255],
            text_rgb: [255, 255, 255],
            text_secondary_rgb: [209, 209, 214],
            text_muted_rgb: [142, 142, 147],
            surfaces: SurfaceTokens {
                window_bg_rgba: [10, 10, 12, 255],
                panel_bg_rgba: [20, 20, 22, 235],
                card_bg_rgba: [28, 28, 30, 245],
                elevated_bg_rgba: [44, 44, 46, 255],
                active_bg_rgba: [58, 58, 60, 255],
                border_rgba: [44, 44, 46, 255],
                border_hover_rgba: [255, 255, 255, 46],
                hover_rgba: [44, 44, 46, 255],
                ..SurfaceTokens::default()
            },
            ..Self::preset_sequoia_monochrome()
        }
    }

    pub fn presets() -> [Self; 3] {
        [
            Self::preset_files_slate(),
            Self::preset_sonoma_pitch(),
            Self::preset_graphite_studio(),
        ]
    }

    pub fn config_path() -> PathBuf {
        crate::config_file_path("theme.ron")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(raw) => ron::from_str::<Self>(&raw)
                .map(Self::sanitize_monochrome)
                .unwrap_or_else(|err| {
                    eprintln!("[penguimde-core] Falha ao ler {}: {err}", path.display());
                    Self::default()
                }),
            Err(_) => Self::default(),
        }
    }

    /// Ensures any loaded theme adheres to the strict macOS monochrome + #007AFF palette.
    fn sanitize_monochrome(mut self) -> Self {
        self.accent_rgb = [0, 122, 255];
        self.text_rgb = [255, 255, 255];
        self.text_secondary_rgb = [209, 209, 214];
        self.text_muted_rgb = [142, 142, 147];
        self
    }

    pub fn save(&self) -> Result<(), String> {
        let pretty = ron::ser::PrettyConfig::default();
        let serialized = ron::ser::to_string_pretty(self, pretty).map_err(|e| e.to_string())?;
        crate::write_config_file(&Self::config_path(), &serialized)
    }
}
