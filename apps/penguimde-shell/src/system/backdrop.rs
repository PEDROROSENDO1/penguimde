use crate::wm::OutputBounds;
use ::image::imageops::FilterType;
use iced::window::Screenshot;
use penguimde_core::config::PenguinConfig;
use penguimde_ui::{BackdropFrame, BackdropPixelFormat};
use serde::Deserialize;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

static NEXT_FRAME_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WallpaperSource {
    Image {
        path: PathBuf,
        modified: Option<SystemTime>,
    },
    SolidRgb([u8; 3]),
}

/// Cached desktop wallpaper canvas (at output resolution, capped at 1920x1080)
/// containing ONLY the desktop wallpaper/background — never any open app windows.
#[derive(Clone)]
pub struct WallpaperBase {
    pub width: u32,
    pub height: u32,
    pub source: WallpaperSource,
    pub rgba: Vec<u8>,
}

impl fmt::Debug for WallpaperBase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WallpaperBase")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("source", &self.source)
            .field("bytes", &self.rgba.len())
            .finish()
    }
}

#[derive(Deserialize)]
struct PilaColorsPayload {
    colors: Option<PilaColors>,
}

#[derive(Deserialize)]
struct PilaColors {
    background: Option<String>,
}

/// Detects the active wallpaper source in priority order without spawning subprocesses:
/// 1. `config.desktop.wallpaper_path`
/// 2. Active wallpaper daemon (`swaybg`, `wbg`, `feh`, `swww`/`awww`)
/// 3. Fallback solid RGB (e.g., compositor desktop color from `query_pila_background_rgb`)
pub fn detect_wallpaper_source(
    config: &PenguinConfig,
    output_name: Option<&str>,
    fallback_rgb: [u8; 3],
) -> WallpaperSource {
    if let Some(ref raw_path) = config.desktop.wallpaper_path {
        let trimmed = raw_path.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return WallpaperSource::Image {
                    modified: file_mtime(&p),
                    path: p,
                };
            }
        }
    }

    if let Some(src) = detect_running_wallpaper_daemon(output_name) {
        return src;
    }

    WallpaperSource::SolidRgb(fallback_rgb)
}

pub fn build_wallpaper_base(source: WallpaperSource, output: OutputBounds) -> WallpaperBase {
    let (cw, ch) = target_canvas_size(output);
    let rgba = match &source {
        WallpaperSource::Image { path, .. } => load_and_cover_image(path, cw, ch)
            .unwrap_or_else(|| render_ambient_rgb([31, 33, 38], cw, ch)),
        WallpaperSource::SolidRgb(rgb) => render_ambient_rgb(*rgb, cw, ch),
    };
    WallpaperBase {
        width: cw,
        height: ch,
        source,
        rgba,
    }
}

/// Builds a compact (`<= 960x540`) RGBA [`iced::widget::image::Handle`] from [`WallpaperBase`]
/// for zero-overhead rendering inside Overview workspace thumbnails and the center stage.
pub fn wallpaper_thumb_handle(wallpaper: &WallpaperBase) -> iced::widget::image::Handle {
    let w = wallpaper.width.max(1);
    let h = wallpaper.height.max(1);
    let max_w = 960u32;
    let max_h = 540u32;
    if w <= max_w && h <= max_h {
        return iced::widget::image::Handle::from_rgba(w, h, wallpaper.rgba.clone());
    }
    if let Some(buf) = ::image::RgbaImage::from_raw(w, h, wallpaper.rgba.clone()) {
        let dyn_img = ::image::DynamicImage::ImageRgba8(buf);
        let resized = dyn_img.resize(max_w, max_h, FilterType::Triangle);
        let rgba = resized.to_rgba8();
        return iced::widget::image::Handle::from_rgba(
            rgba.width().max(1),
            rgba.height().max(1),
            rgba.into_raw(),
        );
    }
    iced::widget::image::Handle::from_rgba(w, h, wallpaper.rgba.clone())
}

/// Composes ONLY the cached wallpaper into a [`BackdropFrame`] for a surface
/// that sits over the desktop, such as the floating dock pill. The dock samples
/// a cropped region of this frame with the same GPU blur used by the Launchpad.
pub fn compose_desktop_backdrop(wallpaper: &WallpaperBase) -> BackdropFrame {
    compose_launchpad_backdrop(wallpaper, None)
}

/// Composes ONLY the cached wallpaper and the live `top_bar` screenshot into a
/// [`BackdropFrame`], completely ignoring all open application windows.
pub fn compose_launchpad_backdrop(
    wallpaper: &WallpaperBase,
    top_bar: Option<&Screenshot>,
) -> BackdropFrame {
    let cw = wallpaper.width.max(1);
    let ch = wallpaper.height.max(1);
    let mut pixels = wallpaper.rgba.clone();

    if let Some(shot) = top_bar {
        blend_top_bar(&mut pixels, cw, ch, shot);
    }

    BackdropFrame {
        id: NEXT_FRAME_ID.fetch_add(1, Ordering::Relaxed),
        width: cw,
        height: ch,
        stride: cw * 4,
        format: BackdropPixelFormat::Rgba8,
        y_invert: false,
        pixels: Arc::new(pixels),
    }
}

fn target_canvas_size(output: OutputBounds) -> (u32, u32) {
    let w = if output.width > 0 {
        output.width as u32
    } else {
        1920
    };
    let h = if output.height > 0 {
        output.height as u32
    } else {
        1080
    };
    // Cap at 1920x1080 preserving aspect ratio so 4K+ monitors stay fast and lean.
    if w <= 1920 && h <= 1080 {
        (w.max(1), h.max(1))
    } else {
        let sx = 1920.0 / w as f32;
        let sy = 1080.0 / h as f32;
        let s = sx.min(sy);
        (
            ((w as f32 * s).round() as u32).max(1),
            ((h as f32 * s).round() as u32).max(1),
        )
    }
}

fn load_and_cover_image(path: &Path, target_w: u32, target_h: u32) -> Option<Vec<u8>> {
    let img = ::image::open(path).ok()?;
    let (iw, ih) = (img.width().max(1), img.height().max(1));
    let scale = (target_w as f32 / iw as f32).max(target_h as f32 / ih as f32);
    let scaled_w = ((iw as f32 * scale).ceil() as u32).max(target_w);
    let scaled_h = ((ih as f32 * scale).ceil() as u32).max(target_h);
    let resized = img.resize_exact(scaled_w, scaled_h, FilterType::Triangle);
    let crop_x = (scaled_w.saturating_sub(target_w)) / 2;
    let crop_y = (scaled_h.saturating_sub(target_h)) / 2;
    let cropped = resized.crop_imm(crop_x, crop_y, target_w, target_h);
    let mut rgba = cropped.to_rgba8();
    // Ensure opaque wallpaper base for clean compositing.
    for px in rgba.as_mut().chunks_exact_mut(4) {
        px[3] = 255;
    }
    Some(rgba.into_raw())
}

fn render_ambient_rgb(base: [u8; 3], w: u32, h: u32) -> Vec<u8> {
    let len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    let mut buf = vec![0u8; len];
    let inv_w = 1.0 / w.max(1) as f32;
    let inv_h = 1.0 / h.max(1) as f32;
    let br = base[0] as f32;
    let bg = base[1] as f32;
    let bb = base[2] as f32;

    for y in 0..h {
        let ny = (y as f32 * inv_h) * 2.0 - 1.0;
        for x in 0..w {
            let nx = (x as f32 * inv_w) * 2.0 - 1.0;
            let dist = ((nx * nx * 0.65 + ny * ny) * 0.5).sqrt().clamp(0.0, 1.0);
            let glow = (1.0 - dist).powf(1.5) * 10.0 - 4.0;
            let idx = ((y * w + x) * 4) as usize;
            buf[idx] = (br + glow).clamp(0.0, 255.0) as u8;
            buf[idx + 1] = (bg + glow).clamp(0.0, 255.0) as u8;
            buf[idx + 2] = (bb + glow * 1.2).clamp(0.0, 255.0) as u8;
            buf[idx + 3] = 255;
        }
    }
    buf
}

fn blend_top_bar(dst: &mut [u8], cw: u32, ch: u32, shot: &Screenshot) {
    let sw = shot.size.width;
    let sh = shot.size.height;
    if sw == 0 || sh == 0 || shot.rgba.len() < (sw as usize * sh as usize * 4) {
        return;
    }

    let dst_bar_h = (((sh as u64) * (cw as u64)) / (sw as u64))
        .max(1)
        .min(ch as u64) as u32;

    if sw == cw && dst_bar_h <= ch {
        // Fast 1:1 path (zero resampling)
        for y in 0..dst_bar_h {
            let row_off = (y as usize) * (cw as usize) * 4;
            let src_row = &shot.rgba[row_off..row_off + (cw as usize) * 4];
            let dst_row = &mut dst[row_off..row_off + (cw as usize) * 4];
            for (s, d) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(4)) {
                blend_premul_px(s, d);
            }
        }
        return;
    }

    for y in 0..dst_bar_h {
        let sy = ((y as u64 * sh as u64) / dst_bar_h as u64).min((sh - 1) as u64) as usize;
        let dst_row_off = (y as usize) * (cw as usize) * 4;
        let src_row_off = sy * (sw as usize) * 4;
        for x in 0..cw {
            let sx = ((x as u64 * sw as u64) / cw as u64).min((sw - 1) as u64) as usize;
            let si = src_row_off + sx * 4;
            let di = dst_row_off + (x as usize) * 4;
            blend_premul_px(&shot.rgba[si..si + 4], &mut dst[di..di + 4]);
        }
    }
}

/// Blends an `iced_wgpu` premultiplied RGBA pixel over an opaque RGBA destination pixel.
#[inline]
fn blend_premul_px(src: &[u8], dst: &mut [u8]) {
    let sa = src[3] as u16;
    if sa == 0 {
        return;
    }
    if sa == 255 {
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
        dst[3] = 255;
        return;
    }
    let inv_a = 255 - sa;
    dst[0] = (src[0] as u16 + (dst[0] as u16 * inv_a + 127) / 255).min(255) as u8;
    dst[1] = (src[1] as u16 + (dst[1] as u16 * inv_a + 127) / 255).min(255) as u8;
    dst[2] = (src[2] as u16 + (dst[2] as u16 * inv_a + 127) / 255).min(255) as u8;
    dst[3] = 255;
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

fn detect_running_wallpaper_daemon(output_name: Option<&str>) -> Option<WallpaperSource> {
    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid_str) = name.to_str() else {
                continue;
            };
            if !pid_str.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let base = entry.path();
            let Ok(comm) = fs::read_to_string(base.join("comm")) else {
                continue;
            };
            let comm = comm.trim();
            if !matches!(comm, "swaybg" | "wbg" | "feh") {
                continue;
            }
            let Ok(raw_cmd) = fs::read(base.join("cmdline")) else {
                continue;
            };
            let args: Vec<String> = raw_cmd
                .split(|&b| b == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .collect();
            if let Some(src) = parse_wallpaper_args(comm, &args) {
                return Some(src);
            }
        }
    }

    if let Some(cache_dir) = dirs::cache_dir() {
        for sub in ["swww", "awww"] {
            let dir = cache_dir.join(sub);
            if let Some(out) = output_name {
                let candidate = dir.join(out);
                if let Some(src) = read_swww_cache_file(&candidate) {
                    return Some(src);
                }
            }
            if let Ok(rd) = fs::read_dir(&dir) {
                for entry in rd.flatten() {
                    if let Some(src) = read_swww_cache_file(&entry.path()) {
                        return Some(src);
                    }
                }
            }
        }
    }

    None
}

fn read_swww_cache_file(path: &Path) -> Option<WallpaperSource> {
    let bytes = fs::read(path).ok()?;
    for line in String::from_utf8_lossy(&bytes).split('\0') {
        let trimmed = line.trim();
        if trimmed.starts_with('/') {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(WallpaperSource::Image {
                    modified: file_mtime(&p),
                    path: p,
                });
            }
        }
    }
    None
}

fn parse_wallpaper_args(comm: &str, args: &[String]) -> Option<WallpaperSource> {
    match comm {
        "swaybg" => {
            let mut color_hex: Option<[u8; 3]> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" | "--image" => {
                        if let Some(val) = args.get(i + 1) {
                            let p = PathBuf::from(val);
                            if p.is_file() {
                                return Some(WallpaperSource::Image {
                                    modified: file_mtime(&p),
                                    path: p,
                                });
                            }
                        }
                        i += 2;
                    }
                    "-c" | "--color" => {
                        if let Some(val) = args.get(i + 1) {
                            color_hex = parse_hex_rgb(val);
                        }
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            color_hex.map(WallpaperSource::SolidRgb)
        }
        "wbg" | "feh" => {
            for arg in args.iter().skip(1) {
                if arg.starts_with('-') {
                    continue;
                }
                let p = PathBuf::from(arg);
                if p.is_file() {
                    return Some(WallpaperSource::Image {
                        modified: file_mtime(&p),
                        path: p,
                    });
                }
            }
            None
        }
        _ => None,
    }
}

pub fn query_pila_background_rgb() -> Option<[u8; 3]> {
    let out = Command::new("pila")
        .args(["msg", "--json", "colors"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_pila_colors_json(&out.stdout)
}

pub fn parse_pila_colors_json(bytes: &[u8]) -> Option<[u8; 3]> {
    let payload: PilaColorsPayload = serde_json::from_slice(bytes).ok()?;
    let hex = payload.colors?.background?;
    parse_hex_rgb(&hex)
}

pub fn parse_hex_rgb(raw: &str) -> Option<[u8; 3]> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if hex.len() < 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::Size;

    #[test]
    fn parses_pila_colors_and_hex_rgb() {
        let json = br##"{"colors":{"background":"#1f2126"},"ok":true}"##;
        assert_eq!(parse_pila_colors_json(json), Some([0x1f, 0x21, 0x26]));
        assert_eq!(parse_hex_rgb("334455"), Some([0x33, 0x44, 0x55]));
        assert_eq!(parse_hex_rgb("#invalid"), None);
    }

    #[test]
    fn parses_swaybg_color_fallback() {
        let args = vec![
            "swaybg".to_string(),
            "-c".to_string(),
            "#102030".to_string(),
        ];
        assert_eq!(
            parse_wallpaper_args("swaybg", &args),
            Some(WallpaperSource::SolidRgb([0x10, 0x20, 0x30]))
        );
    }

    #[test]
    fn composes_top_bar_over_wallpaper_without_apps() {
        let wp = WallpaperBase {
            width: 4,
            height: 4,
            source: WallpaperSource::SolidRgb([100, 100, 100]),
            rgba: vec![100, 100, 100, 255].repeat(16),
        };
        // 4x1 top bar with solid white premultiplied pixel at (0,0) and 50% black at (1,0)
        let mut bar_bytes = vec![0u8; 16];
        bar_bytes[0..4].copy_from_slice(&[255, 255, 255, 255]);
        bar_bytes[4..8].copy_from_slice(&[0, 0, 0, 128]);
        let shot = Screenshot::new(bar_bytes, Size::new(4, 1), 1.0);

        let frame = compose_launchpad_backdrop(&wp, Some(&shot));
        assert_eq!(frame.width, 4);
        assert_eq!(frame.height, 4);
        assert_eq!(&frame.pixels[0..4], &[255, 255, 255, 255]);
        assert!(frame.pixels[4] >= 49 && frame.pixels[4] <= 51);
        // Bottom rows remain pure wallpaper untouched
        assert_eq!(&frame.pixels[16..20], &[100, 100, 100, 255]);
    }
}
