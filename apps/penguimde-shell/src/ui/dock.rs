use crate::system::apps::{AppIndexer, IconHandle};
use crate::ui::{DockContextTarget, Message, SurfaceRole, app_icon};
use crate::wm::WmSnapshot;
use iced::widget::{Space, button, column, container, mouse_area, row, stack, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Vector};
use penguimde_core::config::PenguinConfig;
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::animation::SpringValue;
use penguimde_ui::components::{context_menu_item, divider, with_tooltip};
use penguimde_ui::fonts::bold_font;
use penguimde_ui::glass::{LiquidGlassStyle, liquid_glass};
use penguimde_ui::icons::{self, icon};
use penguimde_ui::theme::{
    MAC_BLUE_NORMAL, MAC_BORDER_HAIRLINE, MAC_TEXT_DESCRIPTION, MAC_TEXT_MUTED, MAC_TEXT_PRIMARY,
    dock_item_button, liquid_glass_surface, popover_surface,
};
use penguimde_ui::{BackdropBlurConfig, BackdropFrame, backdrop_blur, motion_box};
use std::collections::HashSet;
use std::time::Instant;

const MAX_BOUNCE_PX: f32 = 14.0;
const MAX_HOVER_LIFT_PX: f32 = 12.0;

pub fn desired_height(config: &PenguinConfig) -> u32 {
    let icon_size = config.dock.icon_size.clamp(36, 54);
    // Extra vertical room for floating tooltip + 14px launch bounce + dock pill padding + 4px dot + 10px bottom margin
    icon_size + 72
}

/// Exact width of the floating pill's contents (icons, separators, spacing and
/// the pill's own horizontal padding). The surface is `PILL_SIDE_MARGIN` wider
/// on each side so the drop shadow has room; the same margin positions the
/// client-side blur crop so the frost matches the pill exactly.
fn pill_content_width(config: &PenguinConfig, wm: &WmSnapshot) -> f32 {
    let icon = config.dock.icon_size.clamp(36, 54) as f32;
    let pinned = pinned_count(config);
    let unpinned = count_running_unpinned(config, wm);
    let buttons = 1 + pinned + unpinned;
    let separators = 1 + usize::from(unpinned > 0);
    let children = buttons + separators;
    (buttons as f32) * (icon + 4.0)
        + (separators as f32) * 5.0
        + 9.0 * (children.saturating_sub(1) as f32)
        + 24.0
}

/// Horizontal room on each side of the pill for its drop shadow and for the
/// compositor's rounded blur region.
pub const PILL_SIDE_MARGIN: f32 = 24.0;

pub fn desired_width(config: &PenguinConfig, wm: &WmSnapshot) -> u32 {
    (pill_content_width(config, wm) + PILL_SIDE_MARGIN * 2.0)
        .max(240.0)
        .round() as u32
}

#[inline]
fn pinned_count(config: &PenguinConfig) -> usize {
    config.dock.pinned_apps.len()
}

fn pinned_iter(config: &PenguinConfig) -> impl Iterator<Item = &str> {
    config.dock.pinned_apps.iter().map(String::as_str)
}

#[inline]
fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

#[inline]
fn app_id_matches(a: &str, b: &str) -> bool {
    !a.is_empty()
        && !b.is_empty()
        && (a.eq_ignore_ascii_case(b) || contains_ascii_ci(a, b) || contains_ascii_ci(b, a))
}

fn count_running_unpinned(config: &PenguinConfig, wm: &WmSnapshot) -> usize {
    let mut seen: [&str; 6] = [""; 6];
    let mut count = 0usize;
    for w in &wm.windows {
        if w.app_id.is_empty()
            || pinned_iter(config).any(|p| app_id_matches(&w.app_id, p))
            || seen[..count]
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&w.app_id))
        {
            continue;
        }
        seen[count] = w.app_id.as_str();
        count += 1;
        if count >= 6 {
            break;
        }
    }
    count
}

fn bounce_for(app_key: &str, launching: &[(String, Instant)]) -> f32 {
    let key_l = app_key.to_lowercase();
    launching
        .iter()
        .find(|(k, _)| k == &key_l || k.contains(&key_l) || key_l.contains(k.as_str()))
        .map(|(_, started)| {
            let cycle = started.elapsed().as_secs_f32() % 0.78;
            if cycle >= 0.56 {
                return 0.0;
            }
            let u = (cycle / 0.56).clamp(0.0, 1.0);
            // Snappy takeoff and smooth gravity settle
            let shaped = u.powf(0.72);
            let hop = (shaped * std::f32::consts::PI).sin();
            hop * MAX_BOUNCE_PX
        })
        .unwrap_or(0.0)
}

#[allow(clippy::too_many_arguments)]
pub fn view(
    tokens: &ThemeTokens,
    config: &PenguinConfig,
    wm: &WmSnapshot,
    apps: &AppIndexer,
    launching: &[(String, Instant)],
    overlay_role: Option<SurfaceRole>,
    hidden: bool,
    reveal: f32,
    hover_anims: &[SpringValue],
    show_tooltips: bool,
    drop_hover: bool,
    backdrop: Option<&BackdropFrame>,
) -> Element<'static, Message> {
    let reveal = reveal.clamp(0.0, 1.0);
    if hidden && reveal <= 0.005 {
        return mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
            .on_enter(Message::DockHover(true))
            .into();
    }
    let icon_size = config.dock.icon_size.clamp(36, 54) as f32;
    let total_slots = 1 + pinned_count(config) + count_running_unpinned(config, wm);
    // Uniform spacing between dock icons: 9px (8px to 10px per macOS spec)
    let mut items = row![].spacing(9).align_y(Alignment::Center);

    // 1. Launchpad monochrome tile
    let launchpad_hover = hover_anims.first().map(|a| a.value).unwrap_or(0.0);
    let launchpad_btn = dock_tile_button(
        tokens,
        DockTile {
            tile_content: icon(icons::grid_apps(), ((icon_size - 4.0) * 0.50).round()).into(),
            tile_bg: if overlay_role == Some(SurfaceRole::Launchpad) {
                Color::from_rgba(1.0, 1.0, 1.0, 0.16)
            } else {
                Color::TRANSPARENT
            },
            label: "Launchpad".to_string(),
            icon_size,
            running: overlay_role == Some(SurfaceRole::Launchpad),
            focused: overlay_role == Some(SurfaceRole::Launchpad),
            bounce_px: launchpad_hover * MAX_HOVER_LIFT_PX,
            msg: Message::ToggleLaunchpad,
        },
        show_tooltips,
    );
    items = items.push(
        mouse_area(launchpad_btn)
            .on_enter(Message::DockItemEnter(0))
            .on_exit(Message::DockItemExit(0))
            .on_right_press(Message::OpenDockContextMenu(DockContextTarget {
                name: "Launchpad".to_string(),
                app_id: "@launcher".to_string(),
                exec: "@launcher".to_string(),
                pinned_index: None,
                running_window_id: None,
                running_workspace: None,
                slot_index: 0,
                total_slots,
            })),
    );

    items = items.push(dock_separator(tokens, icon_size));

    // 2. Pinned apps
    let mut matched_ids = HashSet::new();
    let mut slot_idx = 1usize;
    for (p_idx, app_key) in pinned_iter(config).enumerate() {
        let running = wm
            .windows
            .iter()
            .find(|w| app_id_matches(&w.app_id, app_key));
        if let Some(w) = running {
            matched_ids.insert(w.app_id.to_lowercase());
        }

        let key_l = app_key.to_lowercase();
        let desktop_app = apps.find_by_app_id(app_key);
        let label = desktop_app
            .map(|a| a.name.to_string())
            .unwrap_or_else(|| pretty_app_name(app_key));
        let exec_cmd = desktop_app
            .map(|a| a.exec.to_string())
            .unwrap_or_else(|| app_key.to_string());
        let icon_handle = desktop_app
            .map(|a| a.icon.clone())
            .unwrap_or_else(|| IconHandle::glyph_from(app_key, 'A'));

        let msg = if let Some(w) = running {
            Message::FocusWindow(w.id.to_string())
        } else {
            Message::DockLaunch {
                key: key_l.clone(),
                exec: exec_cmd.clone(),
            }
        };

        let hover_lift =
            hover_anims.get(slot_idx).map(|a| a.value).unwrap_or(0.0) * MAX_HOVER_LIFT_PX;
        let bounce = if running.is_some() {
            hover_lift
        } else {
            bounce_for(&key_l, launching).max(hover_lift)
        };

        let ctx_target = DockContextTarget {
            name: label.clone(),
            app_id: app_key.to_string(),
            exec: exec_cmd,
            pinned_index: Some(p_idx),
            running_window_id: running.map(|w| w.id.to_string()),
            running_workspace: running.map(|w| w.workspace),
            slot_index: slot_idx,
            total_slots,
        };
        let cur_slot = slot_idx;
        slot_idx += 1;

        let is_focused = running.map(|w| w.focused).unwrap_or(false);
        let btn = dock_app_tile(
            tokens,
            icon_handle,
            label,
            icon_size,
            running.is_some(),
            is_focused,
            bounce,
            msg,
            show_tooltips,
        );
        items = items.push(
            mouse_area(btn)
                .on_enter(Message::DockItemEnter(cur_slot))
                .on_exit(Message::DockItemExit(cur_slot))
                .on_right_press(Message::OpenDockContextMenu(ctx_target)),
        );
    }

    // 3. Running unpinned apps
    let mut seen_unpinned = HashSet::new();
    let mut added_sep = false;
    for w in &wm.windows {
        let id_l = w.app_id.to_lowercase();
        if id_l.is_empty() || matched_ids.contains(&id_l) || !seen_unpinned.insert(id_l.clone()) {
            continue;
        }
        if !added_sep {
            added_sep = true;
            items = items.push(dock_separator(tokens, icon_size));
        }
        let desktop_app = apps.find_by_app_id(&w.app_id);
        let label = desktop_app.map(|a| a.name.to_string()).unwrap_or_else(|| {
            if !w.title.is_empty() {
                w.title.chars().take(24).collect()
            } else {
                pretty_app_name(&w.app_id)
            }
        });
        let exec_cmd = desktop_app.map(|a| a.exec.to_string()).unwrap_or_default();
        let icon_handle = desktop_app
            .map(|a| a.icon.clone())
            .unwrap_or_else(|| IconHandle::glyph_from(&w.app_id, 'W'));

        let ctx_target = DockContextTarget {
            name: label.clone(),
            app_id: desktop_app
                .map(|a| a.app_id.to_string())
                .unwrap_or_else(|| w.app_id.to_string()),
            exec: exec_cmd,
            pinned_index: None,
            running_window_id: Some(w.id.to_string()),
            running_workspace: Some(w.workspace),
            slot_index: slot_idx,
            total_slots,
        };
        let cur_slot = slot_idx;
        slot_idx += 1;
        let hover_lift =
            hover_anims.get(cur_slot).map(|a| a.value).unwrap_or(0.0) * MAX_HOVER_LIFT_PX;

        let btn = dock_app_tile(
            tokens,
            icon_handle,
            label,
            icon_size,
            true,
            w.focused,
            hover_lift,
            Message::FocusWindow(w.id.to_string()),
            show_tooltips,
        );
        items = items.push(
            mouse_area(btn)
                .on_enter(Message::DockItemEnter(cur_slot))
                .on_exit(Message::DockItemExit(cur_slot))
                .on_right_press(Message::OpenDockContextMenu(ctx_target)),
        );
        if seen_unpinned.len() >= 6 {
            break;
        }
    }

    // The pill is exactly the surface minus the side margins, so both the
    // client-side backdrop crop and the Liquid Glass material line up with it
    // pixel-for-pixel.
    let pill_width = (desired_width(config, wm) as f32 - PILL_SIDE_MARGIN * 2.0).max(1.0);
    let mut pill_style = liquid_glass_surface(tokens);
    if drop_hover {
        pill_style.background = Some(Background::Color(Color::from_rgba(0.05, 0.05, 0.07, 0.38)));
        pill_style.border.color = MAC_BLUE_NORMAL;
        pill_style.border.width = 2.0;
    }

    let slide_distance = icon_size + 52.0;
    let slide_y = ((1.0 - reveal) * slide_distance).round();

    // Same GPU blur path as the Launchpad: sample only the desktop region behind
    // the floating pill (`crop`) instead of squeezing the whole wallpaper into
    // it. No compositor layer rule is required, so the frost always shows.
    let pill_height = icon_size + 35.0;
    let output_w = wm.output.width.max(1) as f32;
    let output_h = wm.output.height.max(1) as f32;
    let pill_left = (output_w - pill_width) * 0.5;
    let pill_top = output_h - 10.0 - pill_height + slide_y;
    let pill_crop = [
        (pill_left / output_w).clamp(0.0, 1.0),
        (pill_top / output_h).clamp(0.0, 1.0),
        (pill_width / output_w).clamp(0.0, 1.0),
        (pill_height / output_h).clamp(0.0, 1.0),
    ];

    // The glass material paints the dark body, specular band, rim, chromatic
    // fringe and grain over the fixed backdrop frost below it.
    let glass_content = container(items)
        .width(Length::Fixed(pill_width))
        .align_x(Alignment::Center)
        .padding(Padding {
            top: 2.0,
            bottom: 8.0,
            left: 12.0,
            right: 12.0,
        })
        .style(move |_| pill_style);

    let glass_material = liquid_glass(LiquidGlassStyle {
        border_radius: [26.0; 4],
        tint: Color::from_rgb8(42, 42, 50),
        tint_alpha: 0.55,
        rim_alpha: 0.10,
        specular_alpha: 0.06,
        grain: 0.008,
    });

    let mut pill_stack = stack![glass_content];
    pill_stack = pill_stack.push_under(glass_material);
    if let Some(frame) = backdrop {
        let frost = backdrop_blur(
            frame,
            BackdropBlurConfig {
                blur_progress: 1.0,
                opacity: 1.0,
                scale: 1.0,
                scrim_color: Color::from_rgb8(10, 10, 12),
                scrim_alpha: 0.18,
                saturation: 1.14,
                crop: Some(pill_crop),
                border_radius: [26.0; 4],
                glass: false,
            },
        );
        pill_stack = pill_stack.push_under(frost);
    }
    let dock_pill: Element<'static, Message> = pill_stack.into();
    let sliding_pill = motion_box(dock_pill)
        .offset(Vector::new(0.0, slide_y))
        .interactive(reveal > 0.15);

    let dock_container = container(sliding_pill)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 10.0,
            left: 0.0,
        })
        .align_x(Alignment::Center)
        .align_y(Alignment::End);

    mouse_area(dock_container)
        .on_enter(Message::DockHover(true))
        .on_exit(Message::DockHover(false))
        .into()
}

fn pretty_app_name(raw: &str) -> String {
    let base = raw.split('.').next_back().unwrap_or(raw);
    let mut chars = base.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "Aplicativo".to_string(),
    }
}

fn dock_separator(_tokens: &ThemeTokens, icon_size: f32) -> Element<'static, Message> {
    container(
        container(Space::new().width(1).height(icon_size * 0.60)).style(move |_| {
            container::Style {
                background: Some(Background::Color(MAC_BORDER_HAIRLINE)),
                ..Default::default()
            }
        }),
    )
    .padding(Padding {
        top: MAX_BOUNCE_PX,
        bottom: 7.0,
        left: 2.0,
        right: 2.0,
    })
    .align_y(Alignment::Center)
    .into()
}

/// Minimalist 4px circular indicator dot centered directly below an open application's icon:
/// - `#FFFFFF` when focused, `#AEAEB2` when open in background.
fn open_indicator_dot<'a>(running: bool, focused: bool) -> container::Container<'a, Message> {
    if running {
        let dot_color = if focused {
            MAC_TEXT_PRIMARY
        } else {
            MAC_TEXT_DESCRIPTION
        };
        container(Space::new().width(4.0).height(4.0)).style(move |_| container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
    } else {
        container(Space::new().width(4.0).height(4.0))
    }
}

struct DockTile<'a> {
    tile_content: Element<'a, Message>,
    tile_bg: Color,
    label: String,
    icon_size: f32,
    running: bool,
    focused: bool,
    bounce_px: f32,
    msg: Message,
}

#[allow(clippy::too_many_arguments)]
fn dock_app_tile(
    tokens: &ThemeTokens,
    icon_handle: IconHandle,
    label: String,
    icon_size: f32,
    running: bool,
    focused: bool,
    bounce_px: f32,
    msg: Message,
    show_tooltips: bool,
) -> Element<'static, Message> {
    let tile_size = icon_size - 4.0;
    let tile_bg = if focused {
        Color::from_rgba(1.0, 1.0, 1.0, 0.13)
    } else {
        Color::TRANSPARENT
    };
    dock_tile_button(
        tokens,
        DockTile {
            tile_content: app_icon(&icon_handle, tile_size - 3.0, tokens),
            tile_bg,
            label,
            icon_size,
            running,
            focused,
            bounce_px,
            msg,
        },
        show_tooltips,
    )
}

fn dock_tile_button(
    tokens: &ThemeTokens,
    tile: DockTile<'static>,
    show_tooltips: bool,
) -> Element<'static, Message> {
    let tile_size = tile.icon_size - 4.0;
    let btn_size = tile_size + 8.0;
    let tile_bg = tile.tile_bg;
    let show_tile = tile_bg.a > 0.01;
    let (tile_border, tile_border_width) = if show_tile {
        (Color::from_rgba(1.0, 1.0, 1.0, 0.18), 1.0)
    } else {
        (Color::TRANSPARENT, 0.0)
    };

    let icon_tile = container(tile.tile_content)
        .width(Length::Fixed(tile_size))
        .height(Length::Fixed(tile_size))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: if show_tile {
                Some(Background::Color(tile_bg))
            } else {
                None
            },
            border: Border {
                color: tile_border,
                width: tile_border_width,
                radius: 14.0.into(),
            },
            snap: true,
            ..Default::default()
        });

    let active_style = dock_item_button(tokens, button::Status::Active);
    let hover_style = dock_item_button(tokens, button::Status::Hovered);
    let pressed_style = dock_item_button(tokens, button::Status::Pressed);
    let btn = button(icon_tile)
        .width(Length::Fixed(btn_size))
        .height(Length::Fixed(btn_size))
        .padding(4)
        .on_press(tile.msg)
        .style(move |_, status| match status {
            button::Status::Hovered => hover_style,
            button::Status::Pressed => pressed_style,
            _ => active_style,
        });

    let btn_content: Element<'static, Message> = if show_tooltips {
        with_tooltip(tokens, btn, tile.label, tooltip::Position::Top)
    } else {
        btn.into()
    };
    let lift = tile.bounce_px.clamp(0.0, MAX_BOUNCE_PX);
    let btn_wrapped = container(btn_content).padding(Padding {
        top: (MAX_BOUNCE_PX - lift).max(0.0),
        bottom: lift,
        left: 0.0,
        right: 0.0,
    });

    column![btn_wrapped, open_indicator_dot(tile.running, tile.focused)]
        .spacing(3.0)
        .align_x(Alignment::Center)
        .into()
}

pub fn context_menu_view<'a>(
    tokens: &'a ThemeTokens,
    target: &'a DockContextTarget,
    config: &'a PenguinConfig,
    surface_width: u32,
    icon_size: u32,
    anim_progress: f32,
) -> Element<'a, Message> {
    let menu_w: f32 = 220.0;
    let total = target.total_slots.max(1) as f32;
    let frac = (target.slot_index as f32 + 0.5) / total;
    let surf_w = surface_width.max(240) as f32;
    let left_pad = (frac * surf_w - menu_w * 0.5).clamp(4.0, (surf_w - menu_w - 4.0).max(4.0));

    let mut rows = column![
        container(
            text(&target.name)
                .size(12.0)
                .font(bold_font(tokens))
                .color(MAC_TEXT_MUTED),
        )
        .padding([2, 8]),
        divider(),
    ]
    .spacing(3)
    .width(Length::Fill);

    if target.exec == "@launcher" {
        rows = rows.push(context_menu_item(
            tokens,
            "Abrir Launchpad",
            false,
            Message::ToggleLaunchpad,
        ));
    } else {
        if let Some(ref wid) = target.running_window_id {
            rows = rows.push(context_menu_item(
                tokens,
                "Focar Janela",
                false,
                Message::FocusWindowOnWorkspace {
                    id: wid.clone(),
                    workspace: target.running_workspace,
                },
            ));
            rows = rows.push(context_menu_item(
                tokens,
                "Fechar Janela",
                true,
                Message::CloseWindow(wid.clone()),
            ));
        }
        if !target.exec.is_empty() && !target.exec.starts_with('@') {
            rows = rows.push(context_menu_item(
                tokens,
                "Abrir Nova Instância",
                false,
                Message::DockLaunch {
                    key: target.app_id.to_lowercase(),
                    exec: target.exec.clone(),
                },
            ));
        }
        rows = rows.push(divider());
        // Desktop pinning / trash options
        // Helper to check if app is pinned to desktop
        let is_pinned_desktop = |app_id: &String| {
            let key = app_id.trim().trim_end_matches(".desktop").to_string();
            let same_key = |p: &str| {
                p.trim()
                    .trim_end_matches(".desktop")
                    .eq_ignore_ascii_case(&key)
            };
            config.dock.pinned_desktop_apps.iter().any(|p| same_key(p.as_str()))
        };

        // Show desktop pin/unpin option based on current state
        let desktop_label = if is_pinned_desktop(&target.app_id) {
            "Remover da Área de Trabalho"
        } else {
            "Fixar na Área de Trabalho"
        };
        let desktop_msg = if is_pinned_desktop(&target.app_id) {
            Message::UnpinAppFromDesktop(())
        } else {
            Message::PinAppToDesktop(())
        };

        // Keep existing dock pin options based on whether app is pinned to dock
        if target.pinned_index.is_some() {
            // App is pinned to dock
            rows = rows.push(context_menu_item(
                tokens,
                "Remover da Dock",
                true,
                Message::UnpinApp(target.app_id.clone()),
            ));
            rows = rows.push(divider());
        } else {
            // App is not pinned to dock
            rows = rows.push(context_menu_item(
                tokens,
                "Adicionar à Dock",
                false,
                Message::PinApp(target.app_id.clone()),
            ));
            rows = rows.push(divider());
        }

        rows = rows.push(context_menu_item(
            tokens,
            desktop_label,
            false,
            desktop_msg,
        ));
        rows = rows.push(divider());
        rows = rows.push(context_menu_item(
            tokens,
            "Lixeira",
            true,
            Message::MoveToTrash(()),
        ));
    }

    let menu_panel = container(rows)
        .padding(7)
        .width(Length::Fixed(menu_w))
        .style(move |_| popover_surface(tokens));

    let animated_menu = crate::ui::animated_popup(menu_panel, 0.5, 1.0, anim_progress);
    let positioned_in_dock = row![Space::new().width(Length::Fixed(left_pad)), animated_menu]
        .width(Length::Fixed(surf_w))
        .align_y(Alignment::End);

    let dock_pill_height = (icon_size.clamp(36, 54) + 45) as f32;
    let overlay = container(positioned_in_dock)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::End)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: dock_pill_height + 8.0,
            left: 0.0,
        });

    stack![crate::ui::dismiss_backdrop(), overlay].into()
}
