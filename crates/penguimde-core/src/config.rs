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
    pub launchpad: LaunchpadConfig,
    pub night_light: NightLightConfig,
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
    pub pinned_desktop_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopConfig {
    pub wallpaper_path: Option<String>,
    pub show_desktop_icons: bool,
    pub show_folders: bool,
    pub show_trash: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NightLightMode {
    #[default]
    Manual,
    Automatic,
    Scheduled,
}

impl NightLightMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Automatic => "Automático (Relógio)",
            Self::Scheduled => "Agendado",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NightLightConfig {
    pub enabled: bool,
    pub mode: NightLightMode,
    pub schedule_on: String,
    pub schedule_off: String,
    pub intensity: u32,
}

impl Default for NightLightConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: NightLightMode::Manual,
            schedule_on: "19:00".to_string(),
            schedule_off: "07:00".to_string(),
            intensity: 50,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppFolder {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub app_ids: Vec<String>,
}

impl Default for AppFolder {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Nova Pasta".to_string(),
            icon: None,
            app_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LaunchpadConfig {
    pub hidden_apps: Vec<String>,
    pub folders: Vec<AppFolder>,
}

impl Default for TopBarConfig {
    fn default() -> Self {
        Self {
            height: 30,
            show_clock_seconds: false,
        }
    }
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            wallpaper_path: None,
            show_desktop_icons: true,
            show_folders: true,
            show_trash: true,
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
            pinned_desktop_apps: vec![],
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
