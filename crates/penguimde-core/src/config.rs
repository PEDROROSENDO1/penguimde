use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// General behavior configuration for PenguinDE,
/// persisted in `~/.config/penguimde/config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PenguinConfig {
    pub top_bar: TopBarConfig,
    pub dock: DockConfig,
    pub desktop: DesktopConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TopBarConfig {
    pub height: u32,
    pub show_clock_seconds: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DockConfig {
    pub icon_size: u32,
    pub auto_hide: bool,
    pub pinned_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DesktopConfig {
    pub wallpaper_path: Option<String>,
}

impl Default for TopBarConfig {
    fn default() -> Self {
        Self {
            height: 30,
            show_clock_seconds: false,
        }
    }
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            icon_size: 46,
            auto_hide: true,
            pinned_apps: vec![
                "penguimde-files".to_string(),
                "penguimde-settings".to_string(),
            ],
        }
    }
}

impl PenguinConfig {
    pub fn config_path() -> PathBuf {
        crate::config_file_path("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_else(|err| {
                eprintln!("[penguimde-core] Falha ao ler {}: {err}", path.display());
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let serialized = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::write_config_file(&Self::config_path(), &serialized)
    }
}
