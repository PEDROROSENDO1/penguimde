//! Keyboard layout preferences for the rpila compositor.
//!
//! rpila stores its keymap in `~/.config/pila/config.toml` under `[keyboard]`
//! and watches that file: writing it applies the new layout live, without a
//! session restart. This module reads the current values and rewrites only the
//! `[keyboard]` section, preserving every other section and all comments in
//! the file.

use std::fs;
use std::path::PathBuf;

pub const SECTION: &str = "keyboard";

/// A ready-made XKB keymap. `layout` and `variant` are the names xkbcommon
/// expects (`setxkbmap -layout … -variant …`); the model describes the physical
/// keyboard and `abnt2` is the model used by Brazilian ABNT2 keyboards.
#[derive(Debug, Clone, Copy)]
pub struct LayoutPreset {
    pub label: &'static str,
    pub description: &'static str,
    pub layout: &'static str,
    pub variant: &'static str,
    pub model: &'static str,
}

pub const PRESETS: &[LayoutPreset] = &[
    LayoutPreset {
        label: "ABNT2 (Brasil) — recomendado",
        description: "Teclado brasileiro completo, com a tecla / no padrão ABNT2",
        layout: "br",
        variant: "abnt2",
        model: "abnt2",
    },
    LayoutPreset {
        label: "ABNT (Brasil)",
        description: "Teclado brasileiro antigo (ABNT1)",
        layout: "br",
        variant: "abnt",
        model: "pc105",
    },
    LayoutPreset {
        label: "EUA",
        description: "Layout norte-americano padrão",
        layout: "us",
        variant: "",
        model: "pc105",
    },
    LayoutPreset {
        label: "EUA Internacional",
        description: "Acentos digitados com AltGr",
        layout: "us",
        variant: "altgr-intl",
        model: "pc105",
    },
    LayoutPreset {
        label: "Reino Unido",
        description: "Layout britânico",
        layout: "gb",
        variant: "",
        model: "pc105",
    },
    LayoutPreset {
        label: "Portugal",
        description: "Layout português",
        layout: "pt",
        variant: "",
        model: "pc105",
    },
    LayoutPreset {
        label: "Espanha",
        description: "Layout espanhol",
        layout: "es",
        variant: "",
        model: "pc105",
    },
    LayoutPreset {
        label: "Alemanha",
        description: "Layout alemão",
        layout: "de",
        variant: "",
        model: "pc105",
    },
    LayoutPreset {
        label: "França",
        description: "Layout francês AZERTY",
        layout: "fr",
        variant: "",
        model: "pc105",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardConfig {
    pub layout: String,
    pub variant: String,
    pub model: String,
    pub options: String,
    pub repeat_delay: i32,
    pub repeat_rate: i32,
    pub numlock: bool,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        // Empty layout/variant/model mean "whatever xkbcommon chooses" (the
        // system defaults). Setting ABNT2 is an explicit user choice from the
        // preset list, never something this app silently imposes.
        Self {
            layout: String::new(),
            variant: String::new(),
            model: String::new(),
            options: String::new(),
            repeat_delay: 200,
            repeat_rate: 25,
            numlock: false,
        }
    }
}

impl KeyboardConfig {
    /// The file rpila reads (and watches): `$XDG_CONFIG_HOME/pila/config.toml`,
    /// falling back to `~/.config/pila/config.toml`.
    pub fn config_path() -> PathBuf {
        let home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_else(|| PathBuf::from(".config"));
        home.join("pila").join("config.toml")
    }

    /// Reads the current keymap. A missing or unreadable file means the
    /// defaults; individual unset keys keep their default too.
    pub fn load() -> Self {
        let mut config = Self::default();
        let Ok(raw) = fs::read_to_string(Self::config_path()) else {
            return config;
        };
        let Ok(table) = raw.parse::<toml::Table>() else {
            eprintln!("[penguimde-settings] invalid pila config; keyboard values were not changed");
            return config;
        };
        let Some(keys) = table.get(SECTION).and_then(toml::Value::as_table) else {
            return config;
        };

        if let Some(layout) = keys.get("layout").and_then(toml::Value::as_str) {
            config.layout = layout.to_string();
        }
        if let Some(variant) = keys.get("variant").and_then(toml::Value::as_str) {
            config.variant = variant.to_string();
        }
        if let Some(model) = keys.get("model").and_then(toml::Value::as_str) {
            config.model = model.to_string();
        }
        if let Some(options) = keys.get("options").and_then(toml::Value::as_str) {
            config.options = options.to_string();
        }
        if let Some(delay) = keys.get("repeat-delay").and_then(toml::Value::as_integer) {
            config.repeat_delay = i32::try_from(delay).unwrap_or(config.repeat_delay);
        }
        if let Some(rate) = keys.get("repeat-rate").and_then(toml::Value::as_integer) {
            config.repeat_rate = i32::try_from(rate).unwrap_or(config.repeat_rate);
        }
        if let Some(numlock) = keys.get("numlock").and_then(toml::Value::as_bool) {
            config.numlock = numlock;
        }
        config
    }

    /// Writes the keymap back to rpila's config. Only `[keyboard]` changes;
    /// the rest of the file (outputs, bindings, comments) is kept byte for
    /// byte. rpila's inotify watcher applies the new keymap immediately.
    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        let existing = fs::read_to_string(&path).unwrap_or_default();
        let updated = update_keyboard_section(&existing, self);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("could not create {}: {err}", parent.display()))?;
        }
        fs::write(&path, updated)
            .map_err(|err| format!("could not write {}: {err}", path.display()))
    }
}

/// The lines that make up the `[keyboard]` table, in a stable order.
fn entry_lines(config: &KeyboardConfig) -> [(&'static str, String); 7] {
    [
        ("layout", toml_string(&config.layout)),
        ("variant", toml_string(&config.variant)),
        ("model", toml_string(&config.model)),
        ("options", toml_string(&config.options)),
        ("repeat-delay", config.repeat_delay.to_string()),
        ("repeat-rate", config.repeat_rate.to_string()),
        ("numlock", config.numlock.to_string()),
    ]
}

fn toml_string(value: &str) -> String {
    toml::Value::String(value.to_string()).to_string()
}

fn leading_whitespace(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

fn is_section_header(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with('[') && !trimmed.starts_with('#')
}

fn section_name(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('[')?.split(']').next()?;
    let inner = inner.trim();
    // `[keyboard]` only; array-of-tables (`[[keyboard]]`) aren't ours.
    (!inner.starts_with('[')).then_some(inner)
}

fn key_value(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let (key, _) = trimmed.split_once('=')?;
    Some((key.trim(), trimmed))
}

/// Rewrites the `[keyboard]` table, preserving the rest of the document.
fn update_keyboard_section(raw: &str, config: &KeyboardConfig) -> String {
    let entries = entry_lines(config);
    let mut lines: Vec<String> = raw.lines().map(str::to_string).collect();

    let start = lines
        .iter()
        .position(|line| section_name(line) == Some(SECTION));

    match start {
        None => {
            if !lines.is_empty() && !lines.last().is_some_and(|line| line.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[{SECTION}]"));
            for (key, value) in entries {
                lines.push(format!("{key} = {value}"));
            }
        }
        Some(start) => {
            let end = lines
                .iter()
                .enumerate()
                .skip(start + 1)
                .find(|(_, line)| is_section_header(line))
                .map(|(index, _)| index)
                .unwrap_or(lines.len());

            let mut written = [false; 7];
            for line in lines.iter_mut().take(end).skip(start + 1) {
                let Some((key, _)) = key_value(line) else {
                    continue;
                };
                let Some(index) = entries.iter().position(|(name, _)| *name == key) else {
                    continue;
                };
                let indent = leading_whitespace(line).to_string();
                let (name, value) = &entries[index];
                *line = format!("{indent}{name} = {value}");
                written[index] = true;
            }

            // Insert the missing keys at the end of the table, before its
            // trailing blank lines and comments (so comments stay with the
            // following section).
            let mut insert_at = end;
            while insert_at > start + 1 {
                let previous = lines[insert_at - 1].trim();
                if previous.is_empty() || previous.starts_with('#') {
                    insert_at -= 1;
                } else {
                    break;
                }
            }
            let missing: Vec<String> = entries
                .iter()
                .enumerate()
                .filter(|(index, _)| !written[*index])
                .map(|(_, (key, value))| format!("{key} = {value}"))
                .collect();
            for (offset, line) in missing.into_iter().enumerate() {
                lines.insert(insert_at + offset, line);
            }
        }
    }

    let mut output = lines.join("\n");
    if !output.is_empty() {
        output.push('\n');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abnt2_round_trip() {
        let config = KeyboardConfig {
            layout: "br".into(),
            variant: "abnt2".into(),
            model: "abnt2".into(),
            options: "grp:alt_shift_toggle".into(),
            repeat_delay: 180,
            repeat_rate: 30,
            numlock: true,
        };
        let text = update_keyboard_section("", &config);
        assert!(text.starts_with("[keyboard]\n"));
        assert!(text.contains("layout = \"br\""));
        assert!(text.contains("variant = \"abnt2\""));
        assert!(text.contains("model = \"abnt2\""));
        assert!(text.contains("options = \"grp:alt_shift_toggle\""));
        assert!(text.contains("repeat-delay = 180"));
        assert!(text.contains("repeat-rate = 30"));
        assert!(text.contains("numlock = true"));
    }

    #[test]
    fn other_sections_and_comments_are_preserved() {
        let raw = "# top\n[general]\nfoo = 1\n\n[keyboard]\n# layout comment\nlayout = \"us\"\nrepeat-delay = 200 # ms\n\n[bindings]\n\"Mod+Q\" = \"none\"\n";
        let config = KeyboardConfig {
            layout: "br".into(),
            variant: "abnt2".into(),
            model: "abnt2".into(),
            ..KeyboardConfig::default()
        };
        let text = update_keyboard_section(raw, &config);
        assert!(text.contains("# top\n[general]\nfoo = 1"));
        assert!(text.contains("# layout comment\nlayout = \"br\""));
        assert!(text.contains("repeat-delay = 200"));
        assert!(text.contains("[bindings]\n\"Mod+Q\" = \"none\""));
        // The old inline comment is not carried over, but nothing else moved.
        assert_eq!(text.matches("[keyboard]").count(), 1);
    }
}
