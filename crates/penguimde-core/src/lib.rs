use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub mod config;
pub mod ipc;
pub mod theme;

/// Returns `~/.config/penguimde/<filename>` with a safe local fallback.
pub(crate) fn config_file_path(filename: &str) -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("penguimde")
        .join(filename)
}

/// Creates parent directories if needed and writes `contents` to `path`.
pub(crate) fn write_config_file(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, contents).map_err(|e| e.to_string())
}

/// Spawns a fire-and-forget subprocess on a background thread with stdio detached.
pub fn spawn_detached(program: &'static str, args: &[&str]) {
    let owned_args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    std::thread::spawn(move || {
        let _ = Command::new(program)
            .args(&owned_args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}
