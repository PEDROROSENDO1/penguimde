use crate::system::apps::{AppIndexer, IconHandle, truncate_label_compact};
use crate::ui::launcher::LaunchpadBlurPyramid;
use crate::ui::{Message, app_icon};
use crate::wm::{OutputBounds, WindowInfo, WmSnapshot};
use iced::mouse;
use iced::widget::text::Wrapping;
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, scrollable, stack, text,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Point, Vector};
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::animation::{ease_out_cubic, lerp};
use penguimde_ui::fonts::{bold_font, ui_font};
use penguimde_ui::icons::{self, icon};
use penguimde_ui::theme::{
    MAC_BG_ULTRA_DARK, MAC_BLUE_NORMAL, MAC_TEXT_PRIMARY, MAC_TEXT_SECONDARY,
    overview_close_button, overview_stage_surface, overview_window_surface, with_alpha,
};
use penguimde_ui::{cached_view, motion_box};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct OverviewDragState {
    pub window_id: String,
    pub source_ws: usize,
    pub press_origin: Option<Point>,
    pub cursor: Option<Point>,
    pub is_dragging: bool,
    pub drop_target_ws: Option<usize>,
}

pub struct OverviewViewProps {
    pub tokens: Arc<ThemeTokens>,
    pub wm: Arc<WmSnapshot>,
    pub apps: Arc<AppIndexer>,
    pub wallpaper_handle: image::Handle,
    pub blur_pyramid: LaunchpadBlurPyramid,
    pub selected_ws: usize,
    pub ws_anim: f32,
    pub hovered_win: Option<String>,
    pub drag: Option<OverviewDragState>,
    pub overview_rev: u64,
    pub anim_progress: f32,
}

#[derive(Debug, Clone, Copy)]
struct OverviewMetrics {
    out_w: f32,
    top_pad: f32,
    bottom_pad: f32,
    strip_thumb_w: f32,
    strip_thumb_h: f32,
    strip_gap: f32,
    stage_w: f32,
    stage_h: f32,
    neighbor_w: f32,
    neighbor_h: f32,
    carousel_gap: f32,
}

impl OverviewMetrics {
    fn for_output(output: OutputBounds) -> Self {
        let out_w = if output.width > 0 { output.width as f32 } else { 1920.0 };
        let out_h = if output.height > 0 { output.height as f32 } else { 1080.0 };
        let compact = out_h < 900.0;

        let top_pad = if compact { 38.0 } else { 44.0 };
        let bottom_pad = if compact { 80.0 } else { 92.0 };
        let strip_thumb_w: f32 = if compact { 128.0 } else { 156.0 };
        let strip_thumb_h = (strip_thumb_w * 9.0 / 16.0).round();
        let strip_gap = if compact { 12.0 } else { 16.0 };

        let max_stage_h = (out_h - top_pad - bottom_pad - strip_thumb_h - 44.0).max(260.0);
        let max_stage_w = (out_w * 0.67).min(1180.0).max(520.0);
        let stage_w_from_h = max_stage_h * 16.0 / 9.0;
        let stage_w = max_stage_w.min(stage_w_from_h).round();
        let stage_h = (stage_w * 9.0 / 16.0).round();

        let neighbor_w = (stage_w * 0.22).clamp(150.0, 260.0).round();
        let neighbor_h = (stage_h * 0.84).round();
        let carousel_gap = if compact { 18.0 } else { 26.0 };

        Self {
            out_w,
            top_pad,
            bottom_pad,
            strip_thumb_w,
            strip_thumb_h,
            strip_gap,
            stage_w,
            stage_h,
            neighbor_w,
            neighbor_h,
            carousel_gap,
        }
    }
}

#[inline]
fn grid_dims_for_count(w_count: usize) -> (usize, usize) {
    let cols = match w_count {
        0 | 1 => 1,
        2 => 2,
        3 => 3,
        4 => 2,
        5 | 6 => 3,
        _ => 4,
    };
    let rows = w_count.max(1).div_ceil(cols);
    (cols, rows)
}

/// Computes a balanced `(width, height)` inside `(max_w, max_h)` honoring the window's real aspect ratio.
#[inline]
fn fitted_preview_size(win: &WindowInfo, max_w: f32, max_h: f32) -> (f32, f32) {
    let aspect = if win.width > 0 && win.height > 0 {
        (win.width as f32 / win.height as f32).clamp(0.85, 1.85)
    } else {
        16.0 / 10.0
    };
    let mut w = max_w;
    let mut h = w / aspect;
    if h > max_h {
        h = max_h;
        w = h * aspect;
    }
    (w.round().max(110.0), h.round().max(84.0))
}

/// Extracts a soft, vibrant brand tint RGB from an app's pre-rasterized icon handle.
pub fn dominant_icon_color(icon_handle: &IconHandle, fallback_rgb: [u8; 3]) -> Color {
    let IconHandle::Raster(image::Handle::Rgba { width, height, pixels, .. }) = icon_handle else {
        return Color::from_rgb8(fallback_rgb[0], fallback_rgb[1], fallback_rgb[2]);
    };
    let total_px = (*width as usize).saturating_mul(*height as usize);
    if total_px == 0 || pixels.len() < total_px * 4 {
        return Color::from_rgb8(fallback_rgb[0], fallback_rgb[1], fallback_rgb[2]);
    }
    let step = (total_px / 96).max(1);
    let mut sum_r = 0.0f32;
    let mut sum_g = 0.0f32;
    let mut sum_b = 0.0f32;
    let mut weight_sum = 0.0f32;

    for idx in (0..total_px).step_by(step) {
        let off = idx * 4;
        let a = pixels[off + 3];
        if a < 80 {
            continue;
        }
        let r = pixels[off] as f32;
        let g = pixels[off + 1] as f32;
        let b = pixels[off + 2] as f32;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 1.0 { (max_c - min_c) / max_c } else { 0.0 };
        let luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
        // Prefer chromatic midtones over pure black/white background pixels.
        let chroma_w = (0.25 + sat * 2.2) * (1.0 - (luma - 0.52).abs() * 0.75).max(0.2);
        let w = (a as f32 / 255.0) * chroma_w;
        sum_r += r * w;
        sum_g += g * w;
        sum_b += b * w;
        weight_sum += w;
    }

    if weight_sum <= 0.01 {
        return Color::from_rgb8(fallback_rgb[0], fallback_rgb[1], fallback_rgb[2]);
    }
    Color::from_rgb(
        (sum_r / (weight_sum * 255.0)).clamp(0.08, 0.95),
        (sum_g / (weight_sum * 255.0)).clamp(0.08, 0.95),
        (sum_b / (weight_sum * 255.0)).clamp(0.08, 0.95),
    )
}

/// Computes normalized `(left, top, width, height)` for a window inside a mini-desktop thumbnail.
pub fn mini_window_bounds(
    win: &WindowInfo,
    output: OutputBounds,
    box_w: f32,
    box_h: f32,
) -> (f32, f32, f32, f32) {
    let out_w = if output.width > 0 { output.width as f32 } else { 1920.0 };
    let out_h = if output.height > 0 { output.height as f32 } else { 1080.0 };

    if win.maximized || win.fullscreen {
        return (2.0, 2.0, (box_w - 4.0).max(8.0), (box_h - 4.0).max(6.0));
    }
    if win.width <= 0 || win.height <= 0 {
        return (box_w * 0.14, box_h * 0.14, box_w * 0.72, box_h * 0.72);
    }

    let rx = ((win.x - output.x) as f32 / out_w).clamp(0.0, 0.88);
    let ry = ((win.y - output.y) as f32 / out_h).clamp(0.0, 0.85);
    let rw = (win.width as f32 / out_w).clamp(0.18, 1.0 - rx);
    let rh = (win.height as f32 / out_h).clamp(0.18, 1.0 - ry);

    (
        (rx * box_w).round(),
        (ry * box_h).round(),
        (rw * box_w).round().max(16.0),
        (rh * box_h).round().max(12.0),
    )
}

pub fn view<'a>(props: OverviewViewProps) -> Element<'a, Message> {
    let p = ease_out_cubic(props.anim_progress.clamp(0.0, 1.0));
    let slide_down = ((1.0 - p) * 16.0).round();
    let scale = lerp(0.965, 1.0, p);
    let metrics = OverviewMetrics::for_output(props.wm.output);

    let viewed_pos = props
        .wm
        .workspaces
        .iter()
        .position(|w| w.index == props.selected_ws)
        .unwrap_or(0);
    let is_sliding = (props.ws_anim - viewed_pos as f32).abs() > 0.002;
    let is_dragging = props.drag.as_ref().is_some_and(|d| d.is_dragging);

    let tokens = Arc::clone(&props.tokens);
    let wm = Arc::clone(&props.wm);
    let apps = Arc::clone(&props.apps);
    let wp = props.wallpaper_handle.clone();
    let selected_ws = props.selected_ws;
    let ws_anim = props.ws_anim;
    let hovered_win = props.hovered_win.clone();
    let dragged_id = props
        .drag
        .as_ref()
        .filter(|d| d.is_dragging)
        .map(|d| d.window_id.clone());
    let drop_target_ws = props
        .drag
        .as_ref()
        .filter(|d| d.is_dragging)
        .and_then(|d| d.drop_target_ws);

    let body_content: Element<'a, Message> = if is_sliding {
        build_body(
            &tokens,
            &wm,
            &apps,
            &wp,
            metrics,
            selected_ws,
            ws_anim,
            hovered_win.as_deref(),
            dragged_id.as_deref(),
            drop_target_ws,
        )
    } else {
        let rev = props.overview_rev;
        cached_view(rev, move || {
            build_body(
                &tokens,
                &wm,
                &apps,
                &wp,
                metrics,
                selected_ws,
                viewed_pos as f32,
                hovered_win.as_deref(),
                dragged_id.as_deref(),
                drop_target_ws,
            )
        })
        .into()
    };

    let animated_body = motion_box(body_content)
        .offset(Vector::new(0.0, slide_down))
        .scale(scale)
        .interactive(p > 0.15);

    let mut backdrop_area = mouse_area(
        container(animated_body)
            .padding(Padding {
                top: metrics.top_pad,
                right: 20.0,
                bottom: metrics.bottom_pad,
                left: 20.0,
            })
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_scroll(Message::OverviewScroll)
    .on_press(Message::CloseOverlay);

    if is_dragging {
        backdrop_area = backdrop_area.interaction(mouse::Interaction::Grabbing);
    }

    let bg_dim = container(Space::new().width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(MAC_BG_ULTRA_DARK, 0.56 * p))),
            ..Default::default()
        });

    let blurred_wp = image(props.blur_pyramid.levels[3].clone())
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(ContentFit::Cover)
        .opacity(0.92 * p);

    let mut layers = stack![bg_dim, blurred_wp, backdrop_area]
        .width(Length::Fill)
        .height(Length::Fill);

    if let Some(ref drag) = props.drag
        && drag.is_dragging
        && let Some(cursor) = drag.cursor
        && let Some(win) = props.wm.windows.iter().find(|w| w.id == drag.window_id)
    {
        let ghost = build_drag_ghost(
            &props.tokens,
            &props.apps,
            win,
            cursor,
            drag.source_ws,
            drag.drop_target_ws,
        );
        layers = layers.push(ghost);
    }

    layers.into()
}

#[allow(clippy::too_many_arguments)]
fn build_body(
    tokens: &ThemeTokens,
    wm: &WmSnapshot,
    apps: &AppIndexer,
    wallpaper_handle: &image::Handle,
    metrics: OverviewMetrics,
    selected_ws: usize,
    ws_anim: f32,
    hovered_win: Option<&str>,
    dragged_id: Option<&str>,
    drop_target_ws: Option<usize>,
) -> Element<'static, Message> {
    // 1. TOP: GNOME-style 16:9 Live Workspace Thumbnails Strip
    let mut strip = row![].spacing(metrics.strip_gap).align_y(Alignment::Center);
    for ws in &wm.workspaces {
        let is_viewed = ws.index == selected_ws;
        let is_drop_target = drop_target_ws == Some(ws.index) && dragged_id.is_some();
        let is_drag_source = dragged_id.is_some();

        let thumb = workspace_mini_desktop(
            tokens,
            wm,
            apps,
            wallpaper_handle,
            ws.index,
            metrics.strip_thumb_w,
            metrics.strip_thumb_h,
            is_viewed,
            is_drop_target,
            dragged_id,
        );

        let press_msg = if is_viewed {
            Message::OverviewEnterWorkspace(ws.index)
        } else {
            Message::OverviewSelectWorkspace(ws.index)
        };

        let mut area = mouse_area(
            button(thumb)
                .padding(0)
                .on_press(press_msg)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                }),
        )
        .on_enter(Message::OverviewDropEnter(ws.index))
        .on_exit(Message::OverviewDropExit(ws.index));

        if !is_drag_source {
            area = area.interaction(mouse::Interaction::Pointer);
        }

        let item: Element<'static, Message> = if is_drop_target {
            motion_box(area).scale(1.07).into()
        } else if is_viewed {
            motion_box(area).scale(1.03).into()
        } else {
            area.into()
        };

        strip = strip.push(item);
    }

    // 2. CENTER: Horizontal Workspace Carousel with Peeking Adjacent Desktops
    let carousel = build_workspace_carousel(
        tokens,
        wm,
        apps,
        wallpaper_handle,
        metrics,
        selected_ws,
        ws_anim,
        hovered_win,
        dragged_id,
        drop_target_ws,
    );

    column![
        container(strip)
            .width(Length::Fill)
            .align_x(Alignment::Center),
        container(carousel)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    ]
    .spacing(20)
    .align_x(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

#[allow(clippy::too_many_arguments)]
fn workspace_mini_desktop(
    tokens: &ThemeTokens,
    wm: &WmSnapshot,
    apps: &AppIndexer,
    wallpaper_handle: &image::Handle,
    ws_index: usize,
    thumb_w: f32,
    thumb_h: f32,
    is_viewed: bool,
    is_drop_target: bool,
    dragged_id: Option<&str>,
) -> Element<'static, Message> {
    let wp_img = image(wallpaper_handle.clone())
        .width(Length::Fixed(thumb_w))
        .height(Length::Fixed(thumb_h))
        .content_fit(ContentFit::Cover)
        .border_radius(10.0)
        .opacity(if is_viewed || is_drop_target { 0.96_f32 } else { 0.72_f32 });

    let mut desktop_layers = stack![wp_img]
        .width(Length::Fixed(thumb_w))
        .height(Length::Fixed(thumb_h));

    // Proportional miniature windows positioned inside the 16:9 thumbnail
    let mut mini_count = 0usize;
    for w in &wm.windows {
        if w.workspace != ws_index || w.minimized || dragged_id == Some(w.id.as_str()) {
            continue;
        }
        let (mx, my, mw, mh) = mini_window_bounds(w, wm.output, thumb_w, thumb_h);
        let app_ic = apps
            .find_by_app_id(&w.app_id)
            .map(|a| a.icon.clone())
            .unwrap_or_else(|| IconHandle::glyph_from(&w.app_id, 'W'));
        let tint = dominant_icon_color(&app_ic, tokens.accent_rgb);
        let ic_sz = (mw.min(mh) * 0.44).clamp(9.0, 18.0);
        let is_foc = w.focused;

        let mini_win = container(
            container(app_icon(&app_ic, ic_sz, tokens))
                .width(Length::Fixed(mw))
                .height(Length::Fixed(mh))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.08 + tint.r * 0.14,
                        0.09 + tint.g * 0.14,
                        0.12 + tint.b * 0.14,
                        0.90,
                    ))),
                    border: Border {
                        color: if is_foc {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.45)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.16)
                        },
                        width: 0.75,
                        radius: 4.0.into(),
                    },
                    snap: true,
                    ..Default::default()
                }),
        )
        .padding(Padding {
            top: my,
            left: mx,
            right: 0.0,
            bottom: 0.0,
        })
        .width(Length::Fixed(thumb_w))
        .height(Length::Fixed(thumb_h));

        desktop_layers = desktop_layers.push(mini_win);
        mini_count += 1;
        if mini_count >= 6 {
            break;
        }
    }

    if is_drop_target {
        let drop_tint = container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fixed(thumb_w))
            .height(Length::Fixed(thumb_h))
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(MAC_BLUE_NORMAL, 0.22))),
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
        desktop_layers = desktop_layers.push(drop_tint);
    }

    // Subtle workspace index pill in bottom-right corner
    let index_pill = container(
        container(
            text(ws_index.to_string())
                .size(10.0)
                .font(bold_font(tokens))
                .color(if is_drop_target || is_viewed {
                    MAC_TEXT_PRIMARY
                } else {
                    MAC_TEXT_SECONDARY
                }),
        )
        .padding([1.5, 6.0])
        .style(move |_| container::Style {
            background: Some(Background::Color(if is_drop_target {
                MAC_BLUE_NORMAL
            } else {
                Color::from_rgba8(12, 13, 18, 0.72)
            })),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }),
    )
    .padding(5)
    .width(Length::Fixed(thumb_w))
    .height(Length::Fixed(thumb_h))
    .align_x(Alignment::End)
    .align_y(Alignment::End);

    desktop_layers = desktop_layers.push(index_pill);

    let border_color = if is_drop_target {
        MAC_BLUE_NORMAL
    } else if is_viewed {
        Color::from_rgba(1.0, 1.0, 1.0, 0.92)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.16)
    };
    let border_w = if is_drop_target {
        2.5
    } else if is_viewed {
        2.0
    } else {
        1.0
    };

    container(desktop_layers)
        .width(Length::Fixed(thumb_w))
        .height(Length::Fixed(thumb_h))
        .style(move |_| container::Style {
            border: Border {
                color: border_color,
                width: border_w,
                radius: 10.0.into(),
            },
            snap: true,
            ..Default::default()
        })
        .into()
}

#[allow(clippy::too_many_arguments)]
fn build_workspace_carousel(
    tokens: &ThemeTokens,
    wm: &WmSnapshot,
    apps: &AppIndexer,
    wallpaper_handle: &image::Handle,
    metrics: OverviewMetrics,
    selected_ws: usize,
    ws_anim: f32,
    hovered_win: Option<&str>,
    dragged_id: Option<&str>,
    drop_target_ws: Option<usize>,
) -> Element<'static, Message> {
    let slide_stride = metrics.stage_w + metrics.carousel_gap;
    let viewport_w = (metrics.out_w - 40.0).max(metrics.stage_w);
    let center_x = (viewport_w - metrics.stage_w) * 0.5;
    let stage_pad_y = 0.0;

    let mut carousel_stack = stack![]
        .width(Length::Fixed(viewport_w))
        .height(Length::Fixed(metrics.stage_h));

    for (pos, ws) in wm.workspaces.iter().enumerate() {
        let delta = pos as f32 - ws_anim;
        if delta.abs() > 1.35 {
            continue;
        }
        let abs_d = delta.abs().clamp(0.0, 1.0);
        let is_center = ws.index == selected_ws && abs_d < 0.15;
        let is_drop_target = drop_target_ws == Some(ws.index) && dragged_id.is_some();

        let scale = lerp(1.0, 0.84, abs_d);
        let slide_dx = (delta * slide_stride).round();

        let stage_elem: Element<'static, Message> = if abs_d < 0.65 {
            active_workspace_stage(
                tokens,
                wm,
                apps,
                wallpaper_handle,
                ws.index,
                metrics.stage_w,
                metrics.stage_h,
                hovered_win,
                dragged_id,
                is_drop_target,
            )
        } else {
            // Side peeking desktop preview (scaled gracefully, clickable & drop-target enabled!)
            let peek_card = neighbor_workspace_stage(
                tokens,
                wm,
                apps,
                wallpaper_handle,
                ws.index,
                metrics.stage_w,
                metrics.stage_h,
                is_drop_target,
                dragged_id,
            );
            mouse_area(
                button(peek_card)
                    .padding(0)
                    .on_press(Message::OverviewSelectWorkspace(ws.index))
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    }),
            )
            .on_enter(Message::OverviewDropEnter(ws.index))
            .on_exit(Message::OverviewDropExit(ws.index))
            .interaction(if dragged_id.is_some() {
                mouse::Interaction::Grabbing
            } else {
                mouse::Interaction::Pointer
            })
            .into()
        };

        let positioned = container(stage_elem)
            .padding(Padding {
                top: stage_pad_y,
                left: center_x,
                right: 0.0,
                bottom: 0.0,
            })
            .width(Length::Fixed(viewport_w))
            .height(Length::Fixed(metrics.stage_h));

        let transformed = motion_box(positioned)
            .anchor((center_x + metrics.stage_w * 0.5) / viewport_w.max(1.0), 0.5)
            .offset(Vector::new(slide_dx, 0.0))
            .scale(if is_drop_target && !is_center {
                scale * 1.04
            } else {
                scale
            })
            .interactive(abs_d < 0.15 || abs_d > 0.65);

        carousel_stack = carousel_stack.push(transformed);
    }

    // Clip cleanly to viewport so peeking side previews softly frame the stage.
    let _ = (metrics.neighbor_w, metrics.neighbor_h);
    motion_box(carousel_stack).clip(true).into()
}

#[allow(clippy::too_many_arguments)]
fn neighbor_workspace_stage(
    tokens: &ThemeTokens,
    wm: &WmSnapshot,
    apps: &AppIndexer,
    wallpaper_handle: &image::Handle,
    ws_index: usize,
    stage_w: f32,
    stage_h: f32,
    is_drop_target: bool,
    dragged_id: Option<&str>,
) -> Element<'static, Message> {
    let wp = image(wallpaper_handle.clone())
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h))
        .content_fit(ContentFit::Cover)
        .border_radius(18.0)
        .opacity(if is_drop_target { 0.86_f32 } else { 0.48_f32 });

    let dim = container(Space::new().width(Length::Fill).height(Length::Fill))
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h))
        .style(move |_| container::Style {
            background: Some(Background::Color(if is_drop_target {
                with_alpha(MAC_BLUE_NORMAL, 0.14)
            } else {
                Color::from_rgba8(10, 12, 16, 0.34)
            })),
            border: Border {
                color: if is_drop_target {
                    MAC_BLUE_NORMAL
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                },
                width: if is_drop_target { 2.5 } else { 1.0 },
                radius: 18.0.into(),
            },
            snap: true,
            ..Default::default()
        });

    let ws_windows: Vec<&WindowInfo> = wm
        .windows
        .iter()
        .filter(|w| w.workspace == ws_index && !w.minimized && dragged_id != Some(w.id.as_str()))
        .collect();

    let preview_overlay: Element<'static, Message> = if ws_windows.is_empty() {
        Space::new()
            .width(Length::Fixed(stage_w))
            .height(Length::Fixed(stage_h))
            .into()
    } else {
        let mut grid_layer = stack![]
            .width(Length::Fixed(stage_w))
            .height(Length::Fixed(stage_h));
        for w in ws_windows.iter().take(6) {
            let (mx, my, mw, mh) = mini_window_bounds(w, wm.output, stage_w - 32.0, stage_h - 32.0);
            let app_ic = apps
                .find_by_app_id(&w.app_id)
                .map(|a| a.icon.clone())
                .unwrap_or_else(|| IconHandle::glyph_from(&w.app_id, 'W'));
            let ic_sz = (mw.min(mh) * 0.36).clamp(28.0, 64.0);
            let mini_card = container(
                container(app_icon(&app_ic, ic_sz, tokens))
                    .width(Length::Fixed(mw))
                    .height(Length::Fixed(mh))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba8(20, 22, 28, 0.78))),
                        border: Border {
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                            width: 1.0,
                            radius: 12.0.into(),
                        },
                        ..Default::default()
                    }),
            )
            .padding(Padding {
                top: 16.0 + my,
                left: 16.0 + mx,
                right: 0.0,
                bottom: 0.0,
            })
            .width(Length::Fixed(stage_w))
            .height(Length::Fixed(stage_h));
            grid_layer = grid_layer.push(mini_card);
        }
        grid_layer.into()
    };

    stack![wp, dim, preview_overlay]
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn active_workspace_stage(
    tokens: &ThemeTokens,
    wm: &WmSnapshot,
    apps: &AppIndexer,
    wallpaper_handle: &image::Handle,
    ws_index: usize,
    stage_w: f32,
    stage_h: f32,
    hovered_win: Option<&str>,
    dragged_id: Option<&str>,
    is_drop_target: bool,
) -> Element<'static, Message> {
    let ws_windows: Vec<&WindowInfo> = wm
        .windows
        .iter()
        .filter(|w| w.workspace == ws_index)
        .collect();

    let bg_wallpaper = image(wallpaper_handle.clone())
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h))
        .content_fit(ContentFit::Cover)
        .border_radius(18.0)
        .opacity(0.88_f32);

    let stage_scrim = container(Space::new().width(Length::Fill).height(Length::Fill))
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h))
        .style(move |_| {
            let mut st = overview_stage_surface(is_drop_target);
            if !is_drop_target {
                st.background = Some(Background::Color(Color::from_rgba8(10, 12, 16, 0.24)));
            } else {
                st.background = Some(Background::Color(with_alpha(MAC_BLUE_NORMAL, 0.12)));
            }
            st
        });

    let inner_pad = 28.0f32;
    let avail_w = (stage_w - inner_pad * 2.0).max(200.0);
    let avail_h = (stage_h - inner_pad * 2.0).max(160.0);

    let content: Element<'static, Message> = if ws_windows.is_empty() {
        Space::new().width(Length::Fill).height(Length::Fill).into()
    } else {
        let count = ws_windows.len();
        let (cols, rows) = grid_dims_for_count(count);
        let gap = if count <= 2 { 28.0 } else { 20.0 };
        let title_reserve = 30.0;
        let max_cell_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32)
            .min(if count == 1 { avail_w * 0.66 } else { avail_w });
        let visible_rows = rows.min(2).max(1);
        let max_cell_h = ((avail_h - gap * (visible_rows.saturating_sub(1) as f32))
            / visible_rows as f32
            - title_reserve)
            .min(if count == 1 { avail_h * 0.72 } else { avail_h })
            .max(100.0);

        let mut grid_col = column![].spacing(gap).align_x(Alignment::Center);
        for chunk in ws_windows.chunks(cols) {
            let mut grid_row = row![].spacing(gap).align_y(Alignment::Center);
            for win in chunk {
                let (pw, ph) = fitted_preview_size(win, max_cell_w, max_cell_h);
                let is_hovered = hovered_win == Some(win.id.as_str()) && dragged_id.is_none();
                let is_dragged = dragged_id == Some(win.id.as_str());

                let preview = window_preview_tile(
                    tokens,
                    apps,
                    win,
                    pw,
                    ph,
                    is_hovered,
                    is_dragged,
                    dragged_id.is_some(),
                );
                grid_row = grid_row.push(preview);
            }
            grid_col = grid_col.push(grid_row);
        }

        if rows > 2 {
            scrollable(
                container(grid_col)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            container(grid_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .into()
        }
    };

    let stage_interactive = mouse_area(
        stack![
            bg_wallpaper,
            stage_scrim,
            container(content)
                .padding(inner_pad)
                .width(Length::Fixed(stage_w))
                .height(Length::Fixed(stage_h)),
        ]
        .width(Length::Fixed(stage_w))
        .height(Length::Fixed(stage_h)),
    )
    .on_press(Message::OverviewEnterWorkspace(ws_index));

    stage_interactive.into()
}

#[allow(clippy::too_many_arguments)]
fn window_preview_tile(
    tokens: &ThemeTokens,
    apps: &AppIndexer,
    win: &WindowInfo,
    preview_w: f32,
    preview_h: f32,
    is_hovered: bool,
    is_dragged: bool,
    any_dragging: bool,
) -> Element<'static, Message> {
    let matched_app = apps.find_by_app_id(&win.app_id);
    let app_ic = matched_app
        .map(|a| a.icon.clone())
        .unwrap_or_else(|| IconHandle::glyph_from(&win.app_id, 'W'));
    let app_label = matched_app
        .map(|a| a.name.to_string())
        .unwrap_or_else(|| win.app_id.to_string());
    let brand_rgb = dominant_icon_color(&app_ic, tokens.accent_rgb);
    let win_focused = win.focused;

    let alpha_mul = if is_dragged { 0.20 } else { 1.0 };
    let icon_sz = (preview_w.min(preview_h) * 0.44).clamp(48.0, 92.0);
    let halo_sz = (icon_sz + 28.0).min(preview_h * 0.72);

    // Subtle minimalist top window bar (dots only, zero text noise)
    let dot_alpha = if is_hovered { 0.85 } else { 0.28 } * alpha_mul;
    let dot = |color: Color| {
        container(Space::new().width(6.0).height(6.0)).style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(color, dot_alpha))),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
    };
    let dots_row = if is_hovered {
        row![
            dot(Color::from_rgb8(255, 95, 87)),
            dot(Color::from_rgb8(254, 188, 46)),
            dot(Color::from_rgb8(40, 200, 64)),
        ]
    } else {
        row![dot(Color::WHITE), dot(Color::WHITE), dot(Color::WHITE)]
    }
    .spacing(5)
    .align_y(Alignment::Center);

    let top_chrome = container(
        row![dots_row, Space::new().width(Length::Fill)]
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([8.0, 12.0])
    .width(Length::Fill)
    .height(Length::Fixed(24.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            1.0,
            1.0,
            1.0,
            0.035 * alpha_mul,
        ))),
        border: Border {
            radius: iced::border::Radius {
                top_left: 14.0,
                top_right: 14.0,
                bottom_left: 0.0,
                bottom_right: 0.0,
            },
            ..Default::default()
        },
        ..Default::default()
    });

    // Hero App Image / Emblem centered inside a soft brand-tinted ambient halo
    let halo = container(app_icon(&app_ic, icon_sz, tokens))
        .width(Length::Fixed(halo_sz))
        .height(Length::Fixed(halo_sz))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                brand_rgb,
                (if is_hovered { 0.22 } else { 0.14 }) * alpha_mul,
            ))),
            border: Border {
                color: with_alpha(brand_rgb, 0.22 * alpha_mul),
                width: 1.0,
                radius: (halo_sz * 0.28).into(),
            },
            ..Default::default()
        });

    let body = container(halo)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    let window_box = container(column![top_chrome, body].width(Length::Fill).height(Length::Fill))
        .width(Length::Fixed(preview_w))
        .height(Length::Fixed(preview_h))
        .style(move |_| overview_window_surface(brand_rgb, win_focused, is_hovered, is_dragged));

    let win_id_str = win.id.to_string();
    let mut visual_stack = stack![window_box]
        .width(Length::Fixed(preview_w))
        .height(Length::Fixed(preview_h));

    // Hover-only minimalist circular '×' close button
    if is_hovered && !is_dragged && !any_dragging {
        let close_btn = container(
            button(
                container(icon(icons::close(), 11.0))
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .padding(0)
            .on_press(Message::CloseWindow(win_id_str.clone()))
            .style(|_, status| overview_close_button(status)),
        )
        .padding(8)
        .width(Length::Fixed(preview_w))
        .height(Length::Fixed(preview_h))
        .align_x(Alignment::End)
        .align_y(Alignment::Start);

        visual_stack = visual_stack.push(close_btn);
    }

    // GNOME-style single-line title pill below the window preview
    let raw_title = if win.title.trim().is_empty() {
        app_label.as_str()
    } else {
        win.title.trim()
    };
    let (short_title, _) = truncate_label_compact(raw_title, 26);

    let title_pill = container(
        text(short_title.to_string())
            .size(12.0)
            .font(if is_hovered || win_focused {
                bold_font(tokens)
            } else {
                ui_font(tokens)
            })
            .wrapping(Wrapping::None)
            .color(with_alpha(
                if is_hovered || win_focused {
                    MAC_TEXT_PRIMARY
                } else {
                    MAC_TEXT_SECONDARY
                },
                alpha_mul,
            )),
    )
    .padding([3.0, 10.0])
    .style(move |_| container::Style {
        background: if is_hovered || win_focused {
            Some(Background::Color(Color::from_rgba8(14, 15, 20, 0.78 * alpha_mul)))
        } else {
            None
        },
        border: Border {
            color: if is_hovered {
                Color::from_rgba(1.0, 1.0, 1.0, 0.16 * alpha_mul)
            } else {
                Color::TRANSPARENT
            },
            width: if is_hovered { 1.0 } else { 0.0 },
            radius: 999.0.into(),
        },
        ..Default::default()
    });

    let tile_col = column![visual_stack, title_pill]
        .spacing(7)
        .align_x(Alignment::Center);

    let tile_motion: Element<'static, Message> = if is_hovered && !is_dragged {
        motion_box(tile_col).scale(1.035).into()
    } else {
        tile_col.into()
    };

    let mut area = mouse_area(tile_motion)
        .on_enter(Message::OverviewWinEnter(win_id_str.clone()))
        .on_exit(Message::OverviewWinExit(win_id_str.clone()))
        .on_press(Message::OverviewDragStart {
            id: win_id_str.clone(),
            source_ws: win.workspace,
        })
        .on_middle_press(Message::CloseWindow(win_id_str));

    if is_dragged || any_dragging {
        area = area.interaction(mouse::Interaction::Grabbing);
    } else if is_hovered {
        area = area.interaction(mouse::Interaction::Grab);
    }

    area.into()
}

fn build_drag_ghost(
    tokens: &ThemeTokens,
    apps: &AppIndexer,
    win: &WindowInfo,
    cursor: Point,
    source_ws: usize,
    drop_target_ws: Option<usize>,
) -> Element<'static, Message> {
    let matched_app = apps.find_by_app_id(&win.app_id);
    let app_ic = matched_app
        .map(|a| a.icon.clone())
        .unwrap_or_else(|| IconHandle::glyph_from(&win.app_id, 'W'));
    let app_label = matched_app
        .map(|a| a.name.to_string())
        .unwrap_or_else(|| win.app_id.to_string());
    let brand_rgb = dominant_icon_color(&app_ic, tokens.accent_rgb);

    let ghost_w = 216.0f32;
    let ghost_h = 136.0f32;

    let raw_title = if win.title.trim().is_empty() {
        app_label.as_str()
    } else {
        win.title.trim()
    };
    let (short_title, _) = truncate_label_compact(raw_title, 22);

    let ghost_card = container(
        column![
            app_icon(&app_ic, 56.0, tokens),
            text(short_title.to_string())
                .size(11.5)
                .font(bold_font(tokens))
                .wrapping(Wrapping::None)
                .color(MAC_TEXT_PRIMARY),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(ghost_w))
    .height(Length::Fixed(ghost_h))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| {
        let mut st = overview_window_surface(brand_rgb, true, true, false);
        st.border.color = if drop_target_ws.is_some_and(|t| t != source_ws) {
            MAC_BLUE_NORMAL
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.78)
        };
        st.border.width = 2.0;
        st
    });

    let mut ghost_col = column![ghost_card].spacing(6).align_x(Alignment::Center);
    if let Some(target) = drop_target_ws
        && target != source_ws
    {
        let drop_badge = container(
            text(format!("Mover para Área {target}"))
                .size(11.0)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
        )
        .padding([3.0, 10.0])
        .style(|_| container::Style {
            background: Some(Background::Color(MAC_BLUE_NORMAL)),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        ghost_col = ghost_col.push(drop_badge);
    }

    let dx = (cursor.x - ghost_w * 0.5).round();
    let dy = (cursor.y - ghost_h * 0.5).round();

    motion_box(ghost_col)
        .offset(Vector::new(dx, dy))
        .interactive(false)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_dims_cover_all_counts_compactly() {
        assert_eq!(grid_dims_for_count(1), (1, 1));
        assert_eq!(grid_dims_for_count(2), (2, 1));
        assert_eq!(grid_dims_for_count(3), (3, 1));
        assert_eq!(grid_dims_for_count(4), (2, 2));
        assert_eq!(grid_dims_for_count(6), (3, 2));
        assert_eq!(grid_dims_for_count(8), (4, 2));
    }

    #[test]
    fn dominant_icon_color_extracts_chromatic_pixels() {
        // 4x1 image: 2 transparent pixels + 2 bright orange pixels
        let pixels = vec![
            0, 0, 0, 0,
            255, 255, 255, 10,
            240, 110, 30, 255,
            245, 120, 35, 255,
        ];
        let handle = IconHandle::Raster(image::Handle::from_rgba(4, 1, pixels));
        let col = dominant_icon_color(&handle, [0, 122, 255]);
        assert!(col.r > col.g && col.g > col.b);
    }

    #[test]
    fn mini_window_bounds_stay_inside_thumbnail() {
        let out = OutputBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let win = WindowInfo {
            x: 960,
            y: 0,
            width: 960,
            height: 1080,
            ..Default::default()
        };
        let (x, y, w, h) = mini_window_bounds(&win, out, 160.0, 90.0);
        assert_eq!(x, 80.0);
        assert_eq!(y, 0.0);
        assert_eq!(w, 80.0);
        assert_eq!(h, 90.0);
    }
}
