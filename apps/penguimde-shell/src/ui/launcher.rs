use crate::system::apps::AppIndexer;
use crate::ui::{LauncherContextTarget, Message, app_icon_borrowed_with_opacity, rasterize_ui_svg};
use crate::wm::OutputBounds;
use iced::widget::text::Wrapping;
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, stack, text, text_input, tooltip,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Vector};
use penguimde_core::config::PenguinConfig;
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::animation::{ease_out_cubic, lerp, smoothstep, stagger_progress};
use penguimde_ui::components::{context_menu_item, divider, with_tooltip};
use penguimde_ui::fonts::{bold_font, ui_font};
use penguimde_ui::icons;
use penguimde_ui::theme::{
    MAC_BLUE_NORMAL, MAC_TEXT_MUTED, MAC_TEXT_PRIMARY, launchpad_search_input, popover_surface,
    with_alpha, with_surface_alpha,
};
use penguimde_ui::{BackdropBlurConfig, BackdropFrame, backdrop_blur, motion_box};
use std::sync::OnceLock;

pub const COLS: usize = 7;
pub const ROWS: usize = 5;
pub const PER_PAGE: usize = COLS * ROWS;

pub const SEARCH_INPUT_ID: &str = "penguimde_launchpad_search";

/// Whether the dock already holds `app_id`, matching like the dock itself
/// (case-insensitively, with or without a `.desktop` suffix, and a pinned key
/// may be a running window's app id rather than the desktop entry's stem).
pub fn dock_contains(config: &PenguinConfig, app_id: &str) -> bool {
    let wanted = app_id.trim().trim_end_matches(".desktop").to_lowercase();
    if wanted.is_empty() {
        return false;
    }
    config.dock.pinned_apps.iter().any(|p| {
        let pinned = p.trim().trim_end_matches(".desktop").to_lowercase();
        !pinned.is_empty()
            && (pinned == wanted || wanted.contains(&pinned) || pinned.contains(&wanted))
    })
}

#[inline]
fn search_icon_sm() -> image::Handle {
    static H: OnceLock<image::Handle> = OnceLock::new();
    H.get_or_init(|| rasterize_ui_svg(icons::search(), 28))
        .clone()
}

#[inline]
fn search_icon_lg() -> image::Handle {
    static H: OnceLock<image::Handle> = OnceLock::new();
    H.get_or_init(|| rasterize_ui_svg(icons::search(), 68))
        .clone()
}

#[inline]
fn close_icon_sm() -> image::Handle {
    static H: OnceLock<image::Handle> = OnceLock::new();
    H.get_or_init(|| rasterize_ui_svg(icons::close(), 22))
        .clone()
}

#[inline]
fn chevron_left_icon() -> image::Handle {
    static H: OnceLock<image::Handle> = OnceLock::new();
    H.get_or_init(|| rasterize_ui_svg(icons::chevron_left(), 26))
        .clone()
}

#[inline]
fn chevron_right_icon() -> image::Handle {
    static H: OnceLock<image::Handle> = OnceLock::new();
    H.get_or_init(|| rasterize_ui_svg(icons::chevron_right(), 26))
        .clone()
}

/// Pre-calculated 4-stage Gaussian-approximated blur pyramid of the wallpaper
/// with the dark frosted scrim pre-baked into the pixels, eliminating fullscreen
/// SDF quad overdraw and CPU blur work during Launchpad animations.
#[derive(Clone)]
pub struct LaunchpadBlurPyramid {
    pub levels: [image::Handle; 4],
    pub has_wallpaper: bool,
}

/// Loads the configured wallpaper (or a soft atmospheric fallback matching the desktop),
/// bakes the dark frosted scrim into it, and pre-computes 4 progressive 3-pass blur stages.
pub fn build_launchpad_blur_pyramid(path: Option<&str>) -> LaunchpadBlurPyramid {
    let loaded = load_wallpaper_small(path);
    let has_wallpaper = loaded.is_some();
    let (w, h, mut base_rgba) = loaded.unwrap_or_else(fallback_atmosphere_rgba);

    // Pre-bake 48% #0A0A0C scrim so the GPU doesn't draw a separate 1080p/4K SDF quad every frame.
    bake_dark_scrim(&mut base_rgba, 0.48);

    let make_level = |radius: isize, passes: usize| -> image::Handle {
        let mut buf = base_rgba.clone();
        let mut tmp = vec![0u8; buf.len()];
        for _ in 0..passes {
            box_blur_h(&buf, &mut tmp, w, h, radius);
            box_blur_v(&tmp, &mut buf, w, h, radius);
        }
        image::Handle::from_rgba(w as u32, h as u32, buf)
    };

    if !has_wallpaper {
        // Fallback is already a smooth low-frequency gradient; one soft pass suffices.
        let single = make_level(6, 2);
        return LaunchpadBlurPyramid {
            levels: [single.clone(), single.clone(), single.clone(), single],
            has_wallpaper: false,
        };
    }

    LaunchpadBlurPyramid {
        levels: [
            make_level(2, 2),
            make_level(5, 3),
            make_level(11, 3),
            make_level(18, 3),
        ],
        has_wallpaper: true,
    }
}

fn bake_dark_scrim(rgba: &mut [u8], scrim_alpha: f32) {
    let keep = 1.0 - scrim_alpha.clamp(0.0, 1.0);
    let tint_r = 10.0 * scrim_alpha;
    let tint_g = 10.0 * scrim_alpha;
    let tint_b = 12.0 * scrim_alpha;
    for px in rgba.as_chunks_mut::<4>().0 {
        px[0] = (px[0] as f32 * keep + tint_r).round() as u8;
        px[1] = (px[1] as f32 * keep + tint_g).round() as u8;
        px[2] = (px[2] as f32 * keep + tint_b).round() as u8;
    }
}

fn load_wallpaper_small(path: Option<&str>) -> Option<(usize, usize, Vec<u8>)> {
    let path = path?.trim();
    if path.is_empty() {
        return None;
    }
    let img = ::image::open(path).ok()?;
    let small = img.resize(320, 180, ::image::imageops::FilterType::Triangle);
    let rgba = small.to_rgba8();
    let w = rgba.width() as usize;
    let h = rgba.height() as usize;
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h, rgba.into_raw()))
}

fn fallback_atmosphere_rgba() -> (usize, usize, Vec<u8>) {
    let w = 160usize;
    let h = 90usize;
    let mut buf = vec![0u8; w * h * 4];
    for y in 0..h {
        let ny = (y as f32 / h as f32) * 2.0 - 1.0;
        for x in 0..w {
            let nx = (x as f32 / w as f32) * 2.0 - 1.0;
            let dist = ((nx * nx * 0.6 + ny * ny) * 0.5).sqrt().clamp(0.0, 1.0);
            let glow = (1.0 - dist).powf(1.55);
            let r = (12.0 + glow * 26.0) as u8;
            let g = (14.0 + glow * 29.0) as u8;
            let b = (18.0 + glow * 38.0) as u8;
            let idx = (y * w + x) * 4;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = 255;
        }
    }
    (w, h, buf)
}

/// O(1)-per-pixel sliding-window horizontal box blur with rounded division.
fn box_blur_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, radius: isize) {
    let diam = (radius * 2 + 1) as i32;
    let half = diam / 2;
    let max_x = w as isize - 1;
    for y in 0..h {
        let row_off = y * w * 4;
        let mut sum = [0i32; 4];
        for dx in -radius..=radius {
            let sx = dx.clamp(0, max_x) as usize;
            let idx = row_off + sx * 4;
            sum[0] += src[idx] as i32;
            sum[1] += src[idx + 1] as i32;
            sum[2] += src[idx + 2] as i32;
            sum[3] += src[idx + 3] as i32;
        }
        for x in 0..w {
            let out = row_off + x * 4;
            dst[out] = ((sum[0] + half) / diam) as u8;
            dst[out + 1] = ((sum[1] + half) / diam) as u8;
            dst[out + 2] = ((sum[2] + half) / diam) as u8;
            dst[out + 3] = ((sum[3] + half) / diam) as u8;

            if x + 1 < w {
                let leave = (x as isize - radius).clamp(0, max_x) as usize;
                let enter = (x as isize + radius + 1).clamp(0, max_x) as usize;
                let li = row_off + leave * 4;
                let ei = row_off + enter * 4;
                sum[0] += src[ei] as i32 - src[li] as i32;
                sum[1] += src[ei + 1] as i32 - src[li + 1] as i32;
                sum[2] += src[ei + 2] as i32 - src[li + 2] as i32;
                sum[3] += src[ei + 3] as i32 - src[li + 3] as i32;
            }
        }
    }
}

/// O(1)-per-pixel sliding-window vertical box blur with rounded division.
fn box_blur_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, radius: isize) {
    let diam = (radius * 2 + 1) as i32;
    let half = diam / 2;
    let max_y = h as isize - 1;
    let stride = w * 4;
    for x in 0..w {
        let col_off = x * 4;
        let mut sum = [0i32; 4];
        for dy in -radius..=radius {
            let sy = dy.clamp(0, max_y) as usize;
            let idx = sy * stride + col_off;
            sum[0] += src[idx] as i32;
            sum[1] += src[idx + 1] as i32;
            sum[2] += src[idx + 2] as i32;
            sum[3] += src[idx + 3] as i32;
        }
        for y in 0..h {
            let out = y * stride + col_off;
            dst[out] = ((sum[0] + half) / diam) as u8;
            dst[out + 1] = ((sum[1] + half) / diam) as u8;
            dst[out + 2] = ((sum[2] + half) / diam) as u8;
            dst[out + 3] = ((sum[3] + half) / diam) as u8;

            if y + 1 < h {
                let leave = (y as isize - radius).clamp(0, max_y) as usize;
                let enter = (y as isize + radius + 1).clamp(0, max_y) as usize;
                let li = leave * stride + col_off;
                let ei = enter * stride + col_off;
                sum[0] += src[ei] as i32 - src[li] as i32;
                sum[1] += src[ei + 1] as i32 - src[li + 1] as i32;
                sum[2] += src[ei + 2] as i32 - src[li + 2] as i32;
                sum[3] += src[ei + 3] as i32 - src[li + 3] as i32;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct GridMetrics {
    tile_w: f32,
    tile_h: f32,
    icon_size: f32,
    icon_box: f32,
    col_gap: f32,
    row_gap: f32,
    top_pad: f32,
    bottom_pad: f32,
    grid_w: f32,
    grid_h: f32,
}

impl GridMetrics {
    fn for_output(output: OutputBounds) -> Self {
        let h = if output.height > 0 {
            output.height as f32
        } else {
            1080.0
        };
        if h >= 920.0 {
            let tile_w = 116.0;
            let tile_h = 108.0;
            let col_gap = 24.0;
            let row_gap = 18.0;
            Self {
                tile_w,
                tile_h,
                icon_size: 60.0,
                icon_box: 76.0,
                col_gap,
                row_gap,
                top_pad: 36.0,
                bottom_pad: 96.0,
                grid_w: COLS as f32 * tile_w + (COLS - 1) as f32 * col_gap,
                grid_h: ROWS as f32 * tile_h + (ROWS - 1) as f32 * row_gap,
            }
        } else {
            let tile_w = 102.0;
            let tile_h = 94.0;
            let col_gap = 16.0;
            let row_gap = 10.0;
            Self {
                tile_w,
                tile_h,
                icon_size: 48.0,
                icon_box: 60.0,
                col_gap,
                row_gap,
                top_pad: 22.0,
                bottom_pad: 84.0,
                grid_w: COLS as f32 * tile_w + (COLS - 1) as f32 * col_gap,
                grid_h: ROWS as f32 * tile_h + (ROWS - 1) as f32 * row_gap,
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct LauncherDragState {
    pub app_idx: usize,
    pub press_origin: Option<iced::Point>,
    pub cursor: Option<iced::Point>,
    pub is_dragging: bool,
    pub over_dock: bool,
}

pub struct LauncherViewProps<'a> {
    pub tokens: &'a ThemeTokens,
    pub config: &'a PenguinConfig,
    pub apps: &'a AppIndexer,
    pub output: OutputBounds,
    pub query: &'a str,
    pub matches: &'a [usize],
    pub page: usize,
    pub selected_idx: usize,
    pub kbd_active: bool,
    pub hover_idx: Option<usize>,
    pub hover_prev_idx: Option<usize>,
    pub hover_anim: f32,
    pub hover_prev_anim: f32,
    pub ctx_menu: Option<&'a LauncherContextTarget>,
    pub ctx_anim: f32,
    pub drag: Option<&'a LauncherDragState>,
    pub live_backdrop: Option<&'a BackdropFrame>,
    pub blur_pyramid: &'a LaunchpadBlurPyramid,
    pub anim_value: f32,
    pub closing: bool,
    pub closing_for_launch: bool,
    pub page_anim: f32,
}

pub fn view<'a>(props: LauncherViewProps<'a>) -> Element<'a, Message> {
    let LauncherViewProps {
        tokens,
        config,
        apps,
        output,
        query,
        matches,
        page,
        selected_idx,
        kbd_active,
        hover_idx,
        hover_prev_idx,
        hover_anim,
        hover_prev_anim,
        ctx_menu,
        ctx_anim,
        drag,
        live_backdrop,
        blur_pyramid,
        anim_value,
        closing,
        closing_for_launch,
        page_anim,
    } = props;

    let metrics = GridMetrics::for_output(output);
    let bg_p = anim_value.clamp(0.0, 1.0);
    let interactive = !closing && bg_p > 0.12;
    let is_animating = (anim_value - 1.0).abs() > 0.002 || closing;

    let content_alpha = if !closing {
        ease_out_cubic((bg_p * 1.18).clamp(0.0, 1.0))
    } else {
        smoothstep(0.0, 0.92, bg_p)
    };

    // Scale is applied ONLY to GPU raster icons/badges (never text!), preventing CPU glyph re-rasterization.
    let icon_zoom = if closing_for_launch {
        1.16 - 0.16 * anim_value
    } else {
        1.11 - 0.11 * anim_value
    };

    let total_pages = if matches.is_empty() {
        1
    } else {
        (matches.len() - 1) / PER_PAGE + 1
    };
    let page = page.min(total_pages.saturating_sub(1));

    // 1. Apple Spotlight / Launchpad frosted search capsule (integer-rounded offset keeps glyph cache hot)
    let search_input = text_input("Buscar aplicativos", query)
        .id(SEARCH_INPUT_ID)
        .font(ui_font(tokens))
        .size(14.0)
        .on_input(Message::LauncherQueryChanged)
        .on_submit(Message::LauncherSubmit)
        .padding(Padding {
            top: 9.0,
            right: 36.0,
            bottom: 9.0,
            left: 36.0,
        })
        .width(Length::Fill)
        .style(move |_, status| launchpad_search_input(tokens, status, content_alpha));

    let clear_btn: Element<'a, Message> = if query.is_empty() {
        Space::new().width(Length::Fixed(22.0)).into()
    } else {
        button(
            container(
                image(close_icon_sm())
                    .width(Length::Fixed(11.0))
                    .height(Length::Fixed(11.0))
                    .opacity(content_alpha * 0.85),
            )
            .width(Length::Fixed(20.0))
            .height(Length::Fixed(20.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .padding(0)
        .on_press(Message::LauncherClearQuery)
        .style(move |_, status| {
            let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(Color::from_rgba(
                    1.0,
                    1.0,
                    1.0,
                    (if hot { 0.24 } else { 0.14 }) * content_alpha,
                ))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .into()
    };

    let search_overlay = container(
        row![
            image(search_icon_sm())
                .width(Length::Fixed(14.0))
                .height(Length::Fixed(14.0))
                .opacity(content_alpha * 0.72),
            Space::new().width(Length::Fill),
            clear_btn,
        ]
        .align_y(Alignment::Center)
        .padding([0.0, 12.0]),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_y(Alignment::Center);

    let search_capsule: Element<'a, Message> = mouse_area(
        stack![search_input, search_overlay]
            .width(Length::Fixed(360.0))
            .height(Length::Fixed(38.0)),
    )
    .on_press(Message::Noop)
    .into();

    let search_widget: Element<'a, Message> = if is_animating {
        let search_dy = (-(1.0 - bg_p) * 14.0).round();
        motion_box(search_capsule)
            .offset(Vector::new(0.0, search_dy))
            .interactive(interactive)
            .into()
    } else {
        search_capsule
    };

    let header = row![
        Space::new().width(Length::Fill),
        search_widget,
        Space::new().width(Length::Fill),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    // 2. App Grid Carousel (clipping enabled ONLY during active horizontal page transitions)
    let viewport_w = metrics.grid_w + 36.0;
    let viewport_h = metrics.grid_h + 24.0;
    let slide_span = metrics.grid_w * 0.36;
    let is_sliding = (page_anim - page_anim.round()).abs() > 0.002;

    let carousel_content: Element<'a, Message> = if matches.is_empty() {
        container(
            column![
                image(search_icon_lg())
                    .width(Length::Fixed(34.0))
                    .height(Length::Fixed(34.0))
                    .opacity(content_alpha * 0.45),
                text("Nenhum aplicativo encontrado")
                    .size(16.0)
                    .font(bold_font(tokens))
                    .color(with_alpha(MAC_TEXT_PRIMARY, content_alpha)),
                text("Experimente buscar por outro nome ou comando")
                    .size(13.0)
                    .font(ui_font(tokens))
                    .color(with_alpha(MAC_TEXT_MUTED, content_alpha)),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fixed(viewport_w))
        .height(Length::Fixed(viewport_h))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else {
        let mut page_layers = stack![]
            .width(Length::Fixed(viewport_w))
            .height(Length::Fixed(viewport_h));

        for pg in 0..total_pages {
            let delta = pg as f32 - page_anim;
            if delta.abs() >= 0.98 {
                continue;
            }
            let page_alpha = (1.0 - delta.abs()).powf(0.85) * content_alpha;
            let slide_x = (delta * slide_span).round();
            let start = pg * PER_PAGE;
            let end = (start + PER_PAGE).min(matches.len());
            let slice = &matches[start..end];

            let mut page_col = column![]
                .spacing(metrics.row_gap)
                .align_x(Alignment::Start)
                .width(Length::Fixed(metrics.grid_w));

            for (row_offset, row_chunk) in slice.chunks(COLS).enumerate() {
                let (row_alpha, row_dy) = if is_animating {
                    let phase = if !closing {
                        row_offset as f32 / (ROWS - 1) as f32
                    } else {
                        (ROWS - 1 - row_offset) as f32 / (ROWS - 1) as f32
                    };
                    let spread = if !closing { 0.14 } else { 0.05 };
                    let row_p = stagger_progress(bg_p, phase, spread);
                    let alpha = if !closing {
                        ease_out_cubic((row_p * 1.15).clamp(0.0, 1.0)) * page_alpha
                    } else {
                        smoothstep(0.0, 0.92, row_p) * page_alpha
                    };
                    let dy = ((1.0 - row_p) * if !closing { 10.0 } else { -6.0 }).round();
                    (alpha, dy)
                } else {
                    (page_alpha, 0.0)
                };

                let mut r = row![].spacing(metrics.col_gap).align_y(Alignment::Start);
                for (col_offset, &app_idx) in row_chunk.iter().enumerate() {
                    let global_match_pos = start + row_offset * COLS + col_offset;
                    let is_selected = kbd_active && global_match_pos == selected_idx;
                    let hover_t = if hover_idx == Some(global_match_pos) {
                        hover_anim
                    } else if hover_prev_idx == Some(global_match_pos) {
                        hover_prev_anim
                    } else {
                        0.0
                    }
                    .clamp(0.0, 1.0);

                    let app = &apps.apps[app_idx];
                    let highlight = (hover_t * 0.11).max(if is_selected { 0.14 } else { 0.0 });
                    let border_a = (hover_t * 0.18).max(if is_selected { 0.24 } else { 0.0 });

                    let icon_raw = container(app_icon_borrowed_with_opacity(
                        &app.icon,
                        metrics.icon_size,
                        row_alpha,
                        tokens,
                    ))
                    .width(Length::Fixed(metrics.icon_box))
                    .height(Length::Fixed(metrics.icon_box))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center);

                    let icon_badge: Element<'a, Message> = if highlight > 0.005 {
                        icon_raw
                            .style(move |_| container::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    1.0,
                                    1.0,
                                    1.0,
                                    highlight * row_alpha,
                                ))),
                                border: Border {
                                    color: Color::from_rgba(1.0, 1.0, 1.0, border_a * row_alpha),
                                    width: 1.0,
                                    radius: 18.0.into(),
                                },
                                ..Default::default()
                            })
                            .into()
                    } else {
                        icon_raw.into()
                    };

                    // Scale ONLY the GPU icon badge (leaves text labels at crisp 1.0x -> 0 CPU glyph rasterization).
                    let tile_icon_scale = icon_zoom * (1.0 + hover_t * 0.075);
                    let tile_icon_dy = -hover_t * 2.5;
                    let icon_animated: Element<'a, Message> =
                        if (tile_icon_scale - 1.0).abs() > 0.001 || tile_icon_dy.abs() > 0.05 {
                            motion_box(icon_badge)
                                .scale(tile_icon_scale)
                                .offset(Vector::new(0.0, tile_icon_dy))
                                .into()
                        } else {
                            icon_badge
                        };

                    let label_widget = text(app.short_label.as_str())
                        .size(12.0)
                        .font(ui_font(tokens))
                        .wrapping(Wrapping::None)
                        .color(Color::from_rgba(1.0, 1.0, 1.0, 0.92 * row_alpha));

                    let tile_content = container(
                        column![icon_animated, label_widget]
                            .spacing(4.0)
                            .align_x(Alignment::Center)
                            .width(Length::Fill),
                    )
                    .width(Length::Fixed(metrics.tile_w))
                    .height(Length::Fixed(metrics.tile_h))
                    .padding(4)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center);

                    let tile_with_tip: Element<'a, Message> = if app.label_truncated
                        && !is_animating
                        && !is_sliding
                        && hover_idx == Some(global_match_pos)
                    {
                        with_tooltip(
                            tokens,
                            tile_content,
                            app.name.as_str(),
                            tooltip::Position::Bottom,
                        )
                    } else {
                        tile_content.into()
                    };

                    r = r.push(
                        mouse_area(tile_with_tip)
                            .on_press(Message::LauncherItemPress(app_idx))
                            .interaction(iced::mouse::Interaction::Pointer)
                            .on_enter(Message::LauncherItemEnter(global_match_pos))
                            .on_exit(Message::LauncherItemExit(global_match_pos))
                            .on_right_press(Message::OpenLauncherContextMenuAt {
                                app_idx,
                                row: row_offset,
                                col: col_offset,
                            }),
                    );
                }

                let row_elem: Element<'a, Message> = if row_dy.abs() > 0.5 {
                    motion_box(r)
                        .offset(Vector::new(0.0, row_dy))
                        .interactive(interactive)
                        .into()
                } else {
                    r.into()
                };
                page_col = page_col.push(row_elem);
            }

            let centered_page = container(page_col)
                .width(Length::Fixed(viewport_w))
                .height(Length::Fixed(viewport_h))
                .align_x(Alignment::Center)
                .align_y(Alignment::Start)
                .padding(Padding {
                    top: 12.0,
                    right: 18.0,
                    bottom: 12.0,
                    left: 18.0,
                });

            let page_elem: Element<'a, Message> = if slide_x.abs() > 0.5 || !interactive {
                motion_box(centered_page)
                    .offset(Vector::new(slide_x, 0.0))
                    .interactive(interactive && delta.abs() < 0.35)
                    .into()
            } else {
                centered_page.into()
            };
            page_layers = page_layers.push(page_elem);
        }

        page_layers.into()
    };

    let grid_shell: Element<'a, Message> = if is_sliding {
        motion_box(carousel_content)
            .clip(true)
            .interactive(interactive)
            .into()
    } else {
        carousel_content
    };

    // 3. Morphing Apple Pagination Pill Dots
    let pager: Element<'a, Message> = if total_pages > 1 {
        let mut dots_row = row![].spacing(6).align_y(Alignment::Center);
        if page > 0 {
            dots_row = dots_row.push(pager_arrow_btn(
                chevron_left_icon(),
                content_alpha,
                Message::LauncherPage(page - 1),
            ));
        }
        for pg in 0..total_pages {
            let dist = (page_anim - pg as f32).abs().clamp(0.0, 1.0);
            let active_weight = 1.0 - dist;
            let pill_w = 7.0 + active_weight * 14.0;
            let dot_alpha = (0.30 + 0.70 * active_weight) * content_alpha;
            dots_row = dots_row.push(
                button(Space::new().width(pill_w).height(7.0))
                    .padding([4, 3])
                    .on_press(Message::LauncherPage(pg))
                    .style(move |_, status| {
                        let hovered = matches!(status, button::Status::Hovered);
                        let a = if hovered {
                            (dot_alpha * 1.25).min(content_alpha)
                        } else {
                            dot_alpha
                        };
                        button::Style {
                            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, a))),
                            border: Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    }),
            );
        }
        if page + 1 < total_pages {
            dots_row = dots_row.push(pager_arrow_btn(
                chevron_right_icon(),
                content_alpha,
                Message::LauncherPage(page + 1),
            ));
        }

        let pager_pill: Element<'a, Message> = mouse_area(container(dots_row).padding([2, 8]))
            .on_press(Message::Noop)
            .into();
        if is_animating {
            let pager_dy = ((1.0 - bg_p) * 10.0).round();
            motion_box(pager_pill)
                .offset(Vector::new(0.0, pager_dy))
                .interactive(interactive)
                .into()
        } else {
            pager_pill
        }
    } else {
        Space::new().height(Length::Fixed(24.0)).into()
    };

    let body = column![
        header,
        Space::new().height(Length::Fill),
        grid_shell,
        Space::new().height(Length::Fill),
        pager,
    ]
    .spacing(12)
    .align_x(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fill);

    // No background quad here — the dark scrim is pre-baked into blur_pyramid.
    let content_layer = mouse_area(
        container(body)
            .padding(Padding {
                top: metrics.top_pad,
                right: 32.0,
                bottom: metrics.bottom_pad,
                left: 32.0,
            })
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_scroll(Message::LauncherScroll)
    .on_press(Message::CloseOverlay);

    // 4. Context menu, drag ghost and dock drop hint composed above the content layer
    let out_w = if output.width > 0 {
        output.width as f32
    } else {
        1920.0
    };
    let out_h = if output.height > 0 {
        output.height as f32
    } else {
        1080.0
    };
    let mut foreground_layers = stack![content_layer];

    if let Some(target) = ctx_menu {
        // Context menu accurately anchored to the clicked tile and spring-animated
        let ctx_p = (ctx_anim.clamp(0.0, 1.0) * content_alpha).clamp(0.0, 1.0);
        let is_pinned_dock = dock_contains(config, &target.app_id);

        // Helper to check if app is pinned to desktop
        let is_pinned_desktop = |app_id: &str| {
            let key = app_id.trim().trim_end_matches(".desktop").to_string();
            let same_key = |p: &str| {
                p.trim()
                    .trim_end_matches(".desktop")
                    .eq_ignore_ascii_case(&key)
            };
            config.dock.pinned_desktop_apps.iter().any(|p| same_key(p.as_str()))
        };
        let is_pinned_desktop_app = is_pinned_desktop(&target.app_id);

        let mut menu_rows = column![
            container(
                text(&target.name)
                    .size(12.0)
                    .font(bold_font(tokens))
                    .color(with_alpha(MAC_TEXT_MUTED, ctx_p)),
            )
            .padding([2, 8]),
            divider(),
            context_menu_item(
                tokens,
                "Abrir",
                false,
                Message::LaunchApp(target.exec.clone()),
            ),
        ]
        .spacing(3)
        .width(Length::Fill);

        // Desktop pinning options
        menu_rows = menu_rows.push(context_menu_item(
            tokens,
            if is_pinned_desktop_app {
                "Remover da Área de Trabalho"
            } else {
                "Adicionar na Área de Trabalho"
            },
            false,
            if is_pinned_desktop_app {
                Message::UnpinAppFromDesktop(())
            } else {
                Message::PinAppToDesktop(())
            },
        ));

        // Dock pinning options (existing)
        if is_pinned_dock {
            menu_rows = menu_rows.push(context_menu_item(
                tokens,
                "Remover da Dock",
                true,
                Message::UnpinApp(target.app_id.clone()),
            ));
            menu_rows = menu_rows.push(divider());
        } else {
            menu_rows = menu_rows.push(context_menu_item(
                tokens,
                "Adicionar à Dock",
                false,
                Message::PinApp(target.app_id.clone()),
            ));
            menu_rows = menu_rows.push(divider());
        }

        // Lixeira option
        menu_rows = menu_rows.push(context_menu_item(
            tokens,
            "Lixeira",
            true,
            Message::MoveToTrash(()),
        ));

        let menu_w = 225.0;
        let menu_card = motion_box(
            container(menu_rows)
                .padding(7)
                .width(Length::Fixed(menu_w))
                .style(move |_| with_surface_alpha(popover_surface(tokens), ctx_p)),
        )
        .scale(lerp(0.94, 1.0, ctx_p))
        .offset(Vector::new(0.0, ((1.0 - ctx_p) * 6.0).round()));

        let grid_left = (out_w - metrics.grid_w) * 0.5;
        let available_h =
            (out_h - metrics.top_pad - metrics.bottom_pad - 38.0 - 24.0 - 24.0).max(metrics.grid_h);
        let grid_top = metrics.top_pad + 38.0 + 12.0 + (available_h - metrics.grid_h) * 0.5;
        let tile_x = grid_left + target.col as f32 * (metrics.tile_w + metrics.col_gap);
        let tile_y = grid_top + target.row as f32 * (metrics.tile_h + metrics.row_gap);

        let preferred_x = tile_x + metrics.tile_w + 6.0;
        let left_off = if preferred_x + menu_w + 16.0 > out_w {
            (tile_x - menu_w - 6.0).max(16.0)
        } else {
            preferred_x
        };
        let top_off = tile_y.clamp(60.0, (out_h - 190.0).max(60.0));

        let ctx_overlay = mouse_area(
            container(mouse_area(menu_card).on_press(Message::Noop))
                .padding(Padding {
                    top: top_off,
                    left: left_off,
                    right: 16.0,
                    bottom: 16.0,
                })
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::CloseLauncherContextMenu);

        foreground_layers = foreground_layers.push(ctx_overlay);
    }

    if let Some(drag) = drag
        && drag.is_dragging
    {
        if drag.over_dock {
            let dock_lift = config.dock.icon_size.clamp(36, 54) as f32 + 52.0;
            let hint = container(
                text("Solte para adicionar à Dock")
                    .size(12.5)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
            )
            .padding([8, 14])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.05, 0.05, 0.07, 0.88))),
                border: Border {
                    color: with_alpha(MAC_BLUE_NORMAL, 0.72),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            });

            let hint_layer = container(hint)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::End)
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: dock_lift,
                    left: 0.0,
                });
            foreground_layers = foreground_layers.push(hint_layer);
        } else if let (Some(cursor), Some(app)) = (drag.cursor, apps.apps.get(drag.app_idx)) {
            let ghost_card = container(
                column![
                    app_icon_borrowed_with_opacity(&app.icon, 54.0, 0.96, tokens),
                    text(app.short_label.as_str())
                        .size(11.0)
                        .font(ui_font(tokens))
                        .color(Color::from_rgba(1.0, 1.0, 1.0, 0.92)),
                ]
                .spacing(4.0)
                .align_x(Alignment::Center),
            )
            .width(Length::Fixed(94.0))
            .height(Length::Fixed(94.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.06, 0.06, 0.08, 0.82))),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                    width: 1.0,
                    radius: 18.0.into(),
                },
                ..Default::default()
            });

            let ghost_left = (cursor.x - 47.0).clamp(8.0, (out_w - 102.0).max(8.0));
            let ghost_top = (cursor.y - 118.0).clamp(8.0, (out_h - 102.0).max(8.0));
            let ghost_layer = container(ghost_card)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: ghost_top,
                    right: 0.0,
                    bottom: 0.0,
                    left: ghost_left,
                });
            foreground_layers = foreground_layers.push(ghost_layer);
        }
    }

    let foreground: Element<'a, Message> = foreground_layers.into();

    // 5. GPU Dual-Kawase live desktop blur (preferred) or pre-baked wallpaper pyramid fallback
    if let Some(frame) = live_backdrop {
        let blur_t = if !closing {
            smoothstep(0.0, 0.88, bg_p)
        } else {
            smoothstep(0.0, 0.95, bg_p)
        };
        let bg_opacity = if !closing {
            ease_out_cubic((bg_p * 1.55).clamp(0.0, 1.0))
        } else {
            smoothstep(0.0, 0.85, bg_p)
        };
        let bg_scale = lerp(1.045, 1.0, bg_p);
        let bg_elem = backdrop_blur(
            frame,
            BackdropBlurConfig {
                blur_progress: blur_t,
                opacity: bg_opacity,
                scale: bg_scale,
                scrim_color: Color::from_rgb8(10, 10, 12),
                scrim_alpha: 0.50 * ease_out_cubic(bg_p),
                saturation: 1.14,
                crop: None,
                border_radius: [0.0; 4],
                glass: false,
            },
        );
        // Isolate all foreground quads/images/text into a clipped layer above Layer 0's shader.
        stack![bg_elem, motion_box(foreground).clip(true)].into()
    } else if bg_p < 0.01 {
        foreground
    } else {
        let max_bg_alpha = if blur_pyramid.has_wallpaper {
            0.96
        } else {
            0.94
        };
        let target_alpha = bg_p * max_bg_alpha;
        let bg_elem: Element<'a, Message> = if !blur_pyramid.has_wallpaper {
            image(blur_pyramid.levels[0].clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover)
                .opacity(target_alpha)
                .into()
        } else {
            let stage = bg_p * 3.0;
            let idx0 = (stage.floor() as usize).min(3);
            let idx1 = (idx0 + 1).min(3);
            let frac = (stage - idx0 as f32).clamp(0.0, 1.0);
            if idx1 != idx0 && frac > 0.04 && frac < 0.96 {
                let a1 = target_alpha * frac;
                let a0 = if a1 < 0.999 {
                    (target_alpha * (1.0 - frac)) / (1.0 - a1)
                } else {
                    0.0
                };
                stack![
                    image(blur_pyramid.levels[idx0].clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover)
                        .opacity(a0.clamp(0.0, 1.0)),
                    image(blur_pyramid.levels[idx1].clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover)
                        .opacity(a1.clamp(0.0, 1.0)),
                ]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            } else {
                let chosen = if frac >= 0.96 { idx1 } else { idx0 };
                image(blur_pyramid.levels[chosen].clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .opacity(target_alpha)
                    .into()
            }
        };

        let bg_scale = lerp(1.045, 1.0, bg_p);
        let animated_bg: Element<'a, Message> = if bg_scale > 1.0005 {
            motion_box(bg_elem)
                .scale(bg_scale)
                .interactive(false)
                .into()
        } else {
            bg_elem
        };

        stack![animated_bg, foreground].into()
    }
}

fn pager_arrow_btn<'a>(
    icon_handle: image::Handle,
    alpha: f32,
    msg: Message,
) -> Element<'a, Message> {
    button(
        container(
            image(icon_handle)
                .width(Length::Fixed(13.0))
                .height(Length::Fixed(13.0))
                .opacity(alpha * 0.85),
        )
        .width(Length::Fixed(22.0))
        .height(Length::Fixed(22.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center),
    )
    .padding(0)
    .on_press(msg)
    .style(move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(Color::from_rgba(
                1.0,
                1.0,
                1.0,
                (if hot { 0.16 } else { 0.07 }) * alpha,
            ))),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::apps::{LAUNCHPAD_LABEL_MAX_CHARS, truncate_label_compact};

    #[test]
    fn sliding_blur_preserves_uniform_image_and_size() {
        let w = 24usize;
        let h = 16usize;
        let src = vec![180u8; w * h * 4];
        let mut tmp = vec![0u8; src.len()];
        let mut dst = vec![0u8; src.len()];
        box_blur_h(&src, &mut tmp, w, h, 5);
        box_blur_v(&tmp, &mut dst, w, h, 5);
        assert!(dst.iter().all(|&b| b == 180));
    }

    #[test]
    fn fallback_blur_pyramid_builds_without_wallpaper() {
        let pyramid = build_launchpad_blur_pyramid(None);
        assert!(!pyramid.has_wallpaper);
        assert_eq!(pyramid.levels.len(), 4);
    }

    #[test]
    fn truncate_label_handles_utf8_and_long_names() {
        let (short, trunc1) = truncate_label_compact("Firefox", LAUNCHPAD_LABEL_MAX_CHARS);
        assert_eq!(short, "Firefox");
        assert!(!trunc1);

        let (long, trunc2) =
            truncate_label_compact("Configurações Avançadas", LAUNCHPAD_LABEL_MAX_CHARS);
        assert!(trunc2);
        assert!(long.ends_with('…'));
        assert!(long.chars().count() <= LAUNCHPAD_LABEL_MAX_CHARS);
    }

    #[test]
    fn grid_metrics_fit_compact_and_desktop_outputs() {
        let laptop = GridMetrics::for_output(OutputBounds {
            x: 0,
            y: 0,
            width: 1366,
            height: 768,
        });
        assert!(laptop.top_pad + 38.0 + laptop.grid_h + laptop.bottom_pad <= 768.0);

        let desktop = GridMetrics::for_output(OutputBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        });
        assert!(desktop.top_pad + 38.0 + desktop.grid_h + desktop.bottom_pad <= 1080.0);
    }
}
