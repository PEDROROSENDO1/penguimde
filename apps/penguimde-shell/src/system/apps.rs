use ahash::{AHashMap, AHasher};
use compact_str::{CompactString, ToCompactString};
use iced::widget::{image, svg};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use std::borrow::Cow;
use std::fs;
use std::hash::{Hash, Hasher};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone)]
pub enum IconHandle {
    Svg(svg::Handle),
    Raster(image::Handle),
    Glyph(CompactString),
}

impl IconHandle {
    pub fn glyph_from(name: &str, fallback: char) -> Self {
        let ch = name.chars().next().unwrap_or(fallback).to_ascii_uppercase();
        let mut buf = [0u8; 4];
        Self::Glyph(CompactString::new(ch.encode_utf8(&mut buf)))
    }
}

pub const LAUNCHPAD_LABEL_MAX_CHARS: usize = 14;

#[derive(Debug, Clone)]
pub struct DesktopApp {
    pub name: CompactString,
    pub short_label: CompactString,
    pub label_truncated: bool,
    pub description: CompactString,
    pub exec: CompactString,
    pub app_id: CompactString,
    pub app_id_lower: CompactString,
    pub startup_wm_class_lower: CompactString,
    pub name_lower: CompactString,
    pub exec_bin_lower: CompactString,
    pub icon: IconHandle,
}

pub fn truncate_label_compact(name: &str, max_chars: usize) -> (CompactString, bool) {
    let mut chars = name.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        let mut trimmed: String = collected
            .chars()
            .take(max_chars.saturating_sub(1))
            .collect();
        trimmed.push('…');
        (CompactString::from(trimmed), true)
    } else {
        (CompactString::from(collected), false)
    }
}

struct MatcherState {
    matcher: Matcher,
    haystack_buf: Vec<char>,
}

pub struct AppIndexer {
    pub apps: Vec<DesktopApp>,
    pub fingerprint: u64,
    matcher: Mutex<MatcherState>,
    all_indices: Vec<usize>,
    by_app_id: AHashMap<CompactString, usize>,
    by_wm_class: AHashMap<CompactString, usize>,
    by_name: AHashMap<CompactString, usize>,
}

impl std::fmt::Debug for AppIndexer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppIndexer")
            .field("apps_len", &self.apps.len())
            .field("fingerprint", &self.fingerprint)
            .finish()
    }
}

fn to_ascii_lower_cow(s: &str) -> Cow<'_, str> {
    if s.bytes().all(|b| !b.is_ascii_uppercase()) && s.is_ascii() {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.to_lowercase())
    }
}

impl AppIndexer {
    pub fn load() -> Self {
        let fingerprint = desktop_dirs_fingerprint();
        let icon_index = build_icon_index();
        let mut apps = scan_desktop_entries(&icon_index);
        apps.sort_by(|a, b| a.name_lower.cmp(&b.name_lower));

        let len = apps.len();
        let all_indices = (0..len).collect();
        let mut by_app_id = AHashMap::with_capacity(len);
        let mut by_wm_class = AHashMap::with_capacity(len);
        let mut by_name = AHashMap::with_capacity(len);

        for (i, app) in apps.iter().enumerate() {
            by_app_id.entry(app.app_id_lower.clone()).or_insert(i);
            if !app.startup_wm_class_lower.is_empty() {
                by_wm_class
                    .entry(app.startup_wm_class_lower.clone())
                    .or_insert(i);
            }
            by_name.entry(app.name_lower.clone()).or_insert(i);
        }

        Self {
            apps,
            fingerprint,
            matcher: Mutex::new(MatcherState {
                matcher: Matcher::new(Config::DEFAULT),
                haystack_buf: Vec::with_capacity(128),
            }),
            all_indices,
            by_app_id,
            by_wm_class,
            by_name,
        }
    }

    pub fn search(&self, query: &str) -> Vec<usize> {
        let q = query.trim();
        if q.is_empty() {
            return self.all_indices.clone();
        }
        let pattern = Pattern::parse(q, CaseMatching::Ignore, Normalization::Smart);
        let Ok(mut state) = self.matcher.lock() else {
            return Vec::new();
        };
        let MatcherState {
            matcher,
            haystack_buf,
        } = &mut *state;

        let mut scored: Vec<(u32, usize)> = Vec::with_capacity(self.apps.len());
        for (i, app) in self.apps.iter().enumerate() {
            let s1 = pattern
                .score(Utf32Str::new(&app.name, haystack_buf), matcher)
                .map(|s| s.saturating_add(50));
            let s2 = pattern.score(Utf32Str::new(&app.app_id, haystack_buf), matcher);
            let s3 = pattern.score(Utf32Str::new(&app.description, haystack_buf), matcher);
            if let Some(score) = s1.max(s2).max(s3) {
                scored.push((score, i));
            }
        }
        scored.sort_unstable_by_key(|b| std::cmp::Reverse(b.0));
        scored.into_iter().map(|(_, i)| i).collect()
    }

    /// O(1) exact lookup with zero-allocation fast path, falling back to suffix/substring scan.
    pub fn find_by_app_id(&self, query: &str) -> Option<&DesktopApp> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return None;
        }
        let needle_cow = to_ascii_lower_cow(trimmed);
        let needle = needle_cow.as_ref();

        // 1. O(1) exact match on app_id, startup_wm_class, or name
        if let Some(&idx) = self
            .by_app_id
            .get(needle)
            .or_else(|| self.by_wm_class.get(needle))
            .or_else(|| self.by_name.get(needle))
        {
            return self.apps.get(idx);
        }

        // 2. O(1) exec_bin match if no suffix match precedes it; preserve exact fallback order
        self.apps.iter().find(|a| {
            (a.app_id_lower.ends_with(needle)
                && a.app_id_lower
                    .as_bytes()
                    .get(a.app_id_lower.len().wrapping_sub(needle.len() + 1))
                    == Some(&b'.'))
                || a.exec_bin_lower == needle
                || (!a.startup_wm_class_lower.is_empty()
                    && (a.startup_wm_class_lower.contains(needle)
                        || needle.contains(a.startup_wm_class_lower.as_str())))
                || a.app_id_lower.contains(needle)
                || needle.contains(a.app_id_lower.as_str())
                || a.name_lower.contains(needle)
        })
    }

    pub fn launch(exec: &str) {
        let args = split_exec_args(exec);
        let Some((bin, rest)) = args.split_first() else {
            return;
        };
        let bin = bin.clone();
        let rest = rest.to_vec();
        std::thread::spawn(move || {
            let mut cmd = Command::new(&bin);
            cmd.args(&rest)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            // Detach into its own process group so it outlives shell restarts without spawning `sh`.
            cmd.process_group(0);
            let _ = cmd.spawn();
        });
    }
}

fn split_exec_args(exec: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in exec.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => cur.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !cur.is_empty() {
                    if !is_desktop_field_code(&cur) {
                        args.push(std::mem::take(&mut cur));
                    } else {
                        cur.clear();
                    }
                }
            }
            None => cur.push(ch),
        }
    }
    if !cur.is_empty() && !is_desktop_field_code(&cur) {
        args.push(cur);
    }
    args
}

#[inline]
fn is_desktop_field_code(tok: &str) -> bool {
    matches!(
        tok,
        "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%i" | "%c" | "%k" | "%v" | "%m"
    )
}

fn application_dirs() -> Vec<PathBuf> {
    let mut dirs_to_scan = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/snapd/desktop/applications"),
    ];
    if let Some(data_dir) = dirs::data_dir() {
        dirs_to_scan.push(data_dir.join("applications"));
        dirs_to_scan.push(data_dir.join("flatpak/exports/share/applications"));
    }
    dirs_to_scan
}

/// Fast mtime-based fingerprint of all desktop application directories.
/// Only performs one `stat()` per directory so periodic polling is virtually free.
pub fn desktop_dirs_fingerprint() -> u64 {
    let mut hasher = AHasher::default();
    for dir in application_dirs() {
        dir.hash(&mut hasher);
        if let Ok(meta) = fs::metadata(&dir) {
            true.hash(&mut hasher);
            if let Ok(mtime) = meta.modified()
                && let Ok(dur) = mtime.duration_since(UNIX_EPOCH)
            {
                dur.as_secs().hash(&mut hasher);
                dur.subsec_nanos().hash(&mut hasher);
            }
        } else {
            false.hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn scan_desktop_entries(icon_index: &AHashMap<String, PathBuf>) -> Vec<DesktopApp> {
    let dirs_to_scan = application_dirs();

    let per_dir: Vec<Vec<DesktopApp>> = std::thread::scope(|s| {
        let handles: Vec<_> = dirs_to_scan
            .iter()
            .map(|dir| {
                s.spawn(move || {
                    let mut local = Vec::with_capacity(64);
                    let Ok(entries) = fs::read_dir(dir) else {
                        return local;
                    };
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().and_then(|e| e.to_str()) == Some("desktop")
                            && let Some(app) = parse_desktop_file(&path, icon_index)
                        {
                            local.push(app);
                        }
                    }
                    local
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect()
    });

    let mut seen_names = AHashMap::<CompactString, usize>::with_capacity(128);
    let mut apps = Vec::with_capacity(128);

    for list in per_dir {
        for app in list {
            if let Some(&idx) = seen_names.get(&app.name_lower) {
                apps[idx] = app;
            } else {
                seen_names.insert(app.name_lower.clone(), apps.len());
                apps.push(app);
            }
        }
    }

    apps
}

fn parse_desktop_file(path: &Path, icon_index: &AHashMap<String, PathBuf>) -> Option<DesktopApp> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_desktop_entry = false;
    let mut seen_desktop_entry = false;
    let mut name: Option<&str> = None;
    let mut comment: &str = "";
    let mut exec: Option<&str> = None;
    let mut icon_name: &str = "";
    let mut startup_wm_class: &str = "";
    let mut no_display = false;
    let mut hidden = false;
    let mut entry_type: &str = "";

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if seen_desktop_entry {
                // We already finished [Desktop Entry]; skip [Desktop Action ...] etc.
                break;
            }
            in_desktop_entry = line == "[Desktop Entry]";
            if in_desktop_entry {
                seen_desktop_entry = true;
            }
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "Type" => entry_type = v.trim(),
            "Name" if name.is_none() => name = Some(v.trim()),
            "Comment" if comment.is_empty() => comment = v.trim(),
            "Exec" if exec.is_none() => exec = Some(v.trim()),
            "Icon" if icon_name.is_empty() => icon_name = v.trim(),
            "StartupWMClass" if startup_wm_class.is_empty() => {
                startup_wm_class = v.trim();
            }
            "NoDisplay" => no_display = v.trim().eq_ignore_ascii_case("true"),
            "Hidden" => hidden = v.trim().eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if entry_type != "Application" || no_display || hidden {
        return None;
    }

    let name_str = name?;
    let exec_str = exec?;
    let app_id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name_str)
        .to_compact_string();

    let icon = resolve_icon(icon_name, &app_id, name_str, icon_index);
    let app_id_lower: CompactString = app_id.to_lowercase().into();
    let startup_wm_class_lower: CompactString = startup_wm_class.to_lowercase().into();
    let name_lower: CompactString = name_str.to_lowercase().into();
    let (short_label, label_truncated) =
        truncate_label_compact(name_str, LAUNCHPAD_LABEL_MAX_CHARS);
    let exec_bin_lower = exec_str
        .split_whitespace()
        .next()
        .and_then(|p| Path::new(p).file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase()
        .to_compact_string();

    Some(DesktopApp {
        name: name_str.to_compact_string(),
        short_label,
        label_truncated,
        description: comment.to_compact_string(),
        exec: exec_str.to_compact_string(),
        app_id,
        app_id_lower,
        startup_wm_class_lower,
        name_lower,
        exec_bin_lower,
        icon,
    })
}

fn resolve_icon(
    icon_name: &str,
    app_id: &str,
    app_name: &str,
    index: &AHashMap<String, PathBuf>,
) -> IconHandle {
    let direct_path = Path::new(icon_name);
    let resolved = if !icon_name.is_empty() && direct_path.is_absolute() && direct_path.exists() {
        Some(direct_path.to_path_buf())
    } else {
        let candidates = [icon_name.trim(), app_id.trim(), app_name.trim()];
        candidates.iter().filter(|c| !c.is_empty()).find_map(|c| {
            let lower = to_ascii_lower_cow(c);
            index.get(lower.as_ref()).cloned().or_else(|| {
                lower
                    .rsplit('.')
                    .next()
                    .and_then(|short| index.get(short).cloned())
            })
        })
    };

    if let Some(path) = resolved
        && let Some(ext) = path.extension().and_then(|e| e.to_str())
    {
        if ext.eq_ignore_ascii_case("svg") {
            if let Some(handle) = load_svg_icon_sync(&path) {
                return IconHandle::Raster(handle);
            }
            return IconHandle::Svg(svg::Handle::from_path(path));
        }
        if ext.eq_ignore_ascii_case("png")
            || ext.eq_ignore_ascii_case("jpg")
            || ext.eq_ignore_ascii_case("jpeg")
            || ext.eq_ignore_ascii_case("webp")
            || ext.eq_ignore_ascii_case("ico")
        {
            if let Some(handle) = load_raster_icon_sync(&path) {
                return IconHandle::Raster(handle);
            }
            return IconHandle::Raster(image::Handle::from_path(path));
        }
    }

    IconHandle::glyph_from(app_name, 'A')
}

/// Pre-rasterizes an SVG icon into a crisp 128x128 straight-RGBA handle at startup so
/// Launchpad's GPU scale/fade animations never trigger per-frame CPU `resvg` passes.
fn load_svg_icon_sync(path: &Path) -> Option<image::Handle> {
    const TARGET: f32 = 128.0;
    let data = fs::read(path).ok()?;
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(&data, &opt).ok()?;
    let size = tree.size();
    if size.width() <= 0.0 || size.height() <= 0.0 {
        return None;
    }
    let fit = (TARGET / size.width()).min(TARGET / size.height());
    let w = (size.width() * fit).round().clamp(1.0, TARGET) as u32;
    let h = (size.height() * fit).round().clamp(1.0, TARGET) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    let transform =
        resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let mut rgba = pixmap.take();
    // tiny_skia outputs premultiplied alpha, whereas iced_wgpu's raster image pipeline blends straight RGBA.
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a > 0 && a < 255 {
            let a16 = a as u16;
            let half = a16 / 2;
            px[0] = (((px[0] as u16) * 255 + half) / a16).min(255) as u8;
            px[1] = (((px[1] as u16) * 255 + half) / a16).min(255) as u8;
            px[2] = (((px[2] as u16) * 255 + half) / a16).min(255) as u8;
        }
    }
    Some(image::Handle::from_rgba(w, h, rgba))
}

/// Pre-decodes a raster icon into a compact (<= 128x128) RGBA handle so `iced_wgpu`
/// uploads and renders it synchronously on the very first Launchpad frame without
/// waiting for the async image worker.
fn load_raster_icon_sync(path: &Path) -> Option<image::Handle> {
    let img = ::image::open(path).ok()?;
    let resized = if img.width() > 128 || img.height() > 128 {
        img.resize(128, 128, ::image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    if w == 0 || h == 0 {
        return None;
    }
    Some(image::Handle::from_rgba(w, h, rgba.into_raw()))
}

fn build_icon_index() -> AHashMap<String, PathBuf> {
    let mut roots: Vec<PathBuf> = vec![
        PathBuf::from("/usr/share/icons/Papirus"),
        PathBuf::from("/usr/share/icons/Papirus-Dark"),
        PathBuf::from("/usr/share/icons/Adwaita"),
        PathBuf::from("/usr/share/icons/breeze"),
        PathBuf::from("/usr/share/icons/hicolor"),
        PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor"),
    ];
    if let Some(data_dir) = dirs::data_dir() {
        roots.push(data_dir.join("icons/hicolor"));
        roots.push(data_dir.join("icons"));
    }

    // Prefer 64x64 / 128x128 / SVG over 256x256 to reduce decoded RGBA GPU texture memory by up to 16x.
    const SUBDIRS: [&str; 8] = [
        "64x64/apps",
        "128x128/apps",
        "scalable/apps",
        "apps/scalable",
        "48x48/apps",
        "32x32/apps",
        "256x256/apps",
        "",
    ];

    let per_root: Vec<AHashMap<String, PathBuf>> = std::thread::scope(|s| {
        let mut handles: Vec<_> = roots
            .iter()
            .map(|root| {
                s.spawn(move || {
                    let mut local = AHashMap::with_capacity(256);
                    for sub in SUBDIRS {
                        let dir = if sub.is_empty() {
                            root.clone()
                        } else {
                            root.join(sub)
                        };
                        index_dir(&dir, &mut local);
                    }
                    local
                })
            })
            .collect();
        handles.push(s.spawn(|| {
            let mut local = AHashMap::with_capacity(64);
            index_dir(Path::new("/usr/share/pixmaps"), &mut local);
            local
        }));
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect()
    });

    let mut index = AHashMap::with_capacity(1024);
    for local in per_root {
        for (k, v) in local {
            index.entry(k).or_insert(v);
        }
    }
    index
}

fn index_dir(dir: &Path, index: &mut AHashMap<String, PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if ft.is_dir() || (ft.is_symlink() && !path.is_file()) {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !(ext.eq_ignore_ascii_case("svg") || ext.eq_ignore_ascii_case("png")) {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            let key_cow = to_ascii_lower_cow(stem);
            if !index.contains_key(key_cow.as_ref()) {
                index.insert(key_cow.into_owned(), path);
            }
        }
    }
}
