use crate::fonts::{bold_font, ui_font};
use crate::theme::{
    MAC_BLUE_NORMAL, MAC_BORDER_HAIRLINE, MAC_BORDER_HOVER, MAC_SURFACE_ACTIVE, MAC_SURFACE_HOVER,
    MAC_SURFACE_PANEL, MAC_TEXT_DESCRIPTION, MAC_TEXT_MUTED, MAC_TEXT_PRIMARY, MAC_TEXT_SECONDARY,
    card_surface, ghost_button, glass_panel, modal_surface, popover_surface, primary_button,
    tooltip_surface,
};
use iced::widget::{Space, button, column, container, row, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length};
use penguimde_core::theme::ThemeTokens;

pub fn glass_card<'a, Message: 'a>(
    tokens: &'a ThemeTokens,
    content: impl Into<Element<'a, Message>>,
) -> container::Container<'a, Message> {
    let pad = tokens.spacing.md;
    container(content)
        .padding(pad)
        .style(move |_| card_surface(tokens))
}

pub fn floating_panel<'a, Message: 'a>(
    tokens: &'a ThemeTokens,
    content: impl Into<Element<'a, Message>>,
) -> container::Container<'a, Message> {
    let pad = tokens.spacing.lg;
    container(content)
        .padding(pad)
        .style(move |_| glass_panel(tokens))
}

/// Popover container (`#1C1C1E`, radius `12.0`, 1px hairline border `rgba(255, 255, 255, 0.10)`).
pub fn popover_panel<'a, Message: 'a>(
    tokens: &'a ThemeTokens,
    content: impl Into<Element<'a, Message>>,
) -> container::Container<'a, Message> {
    container(content)
        .padding(12)
        .style(move |_| popover_surface(tokens))
}

/// macOS Alert / Sheet Confirmation Dialog:
/// - Title in `#FFFFFF` (`15px–16px` bold)
/// - Description in `#AEAEB2` (`13px`)
/// - Generous spacing (`16px–20px`)
/// - Right-aligned buttons with `border::Radius(8.0)` and `[8, 16]` padding
/// - Cancel button in dark gray (`#2C2C2E`) on the left and Confirm button in classic macOS blue (`#007AFF`) on the right.
pub fn confirm_modal<'a, Message: Clone + 'a>(
    tokens: &'a ThemeTokens,
    title: impl text::IntoFragment<'a>,
    description: impl text::IntoFragment<'a>,
    cancel_label: impl text::IntoFragment<'a>,
    on_cancel: Message,
    confirm_label: impl text::IntoFragment<'a>,
    on_confirm: Message,
) -> container::Container<'a, Message> {
    let header_block = column![
        text(title)
            .size(15.5)
            .font(bold_font(tokens))
            .color(MAC_TEXT_PRIMARY),
        text(description)
            .size(13.0)
            .font(ui_font(tokens))
            .color(MAC_TEXT_DESCRIPTION),
    ]
    .spacing(6.0)
    .width(Length::Fill);

    let actions = row![
        Space::new().width(Length::Fill),
        secondary_button(tokens, cancel_label, on_cancel),
        accent_button(tokens, confirm_label, on_confirm),
    ]
    .spacing(10.0)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(column![header_block, actions].spacing(18.0))
        .padding(18.0)
        .style(move |_| modal_surface(tokens))
}

pub fn section_header<'a, Message: 'a>(
    tokens: &'a ThemeTokens,
    title: impl text::IntoFragment<'a>,
    subtitle: impl text::IntoFragment<'a>,
) -> Element<'a, Message> {
    column![
        text(title)
            .size(16.0)
            .font(bold_font(tokens))
            .color(MAC_TEXT_PRIMARY),
        text(subtitle)
            .size(12.0)
            .font(ui_font(tokens))
            .color(MAC_TEXT_MUTED),
    ]
    .spacing(3.0)
    .width(Length::Fill)
    .into()
}

/// Primary confirmation/action button in Classic macOS Blue (`#007AFF`, hover `#0066D6`, pressed `#0051A8`),
/// radius `8.0`, padding `[8, 16]`, bold white text.
pub fn accent_button<'a, Message: Clone + 'a>(
    tokens: &ThemeTokens,
    label: impl text::IntoFragment<'a>,
    on_press: Message,
) -> button::Button<'a, Message> {
    let s_active = primary_button(tokens, button::Status::Active);
    let s_hovered = primary_button(tokens, button::Status::Hovered);
    let s_pressed = primary_button(tokens, button::Status::Pressed);
    let s_disabled = primary_button(tokens, button::Status::Disabled);
    button(
        text(label)
            .size(13.0)
            .font(bold_font(tokens))
            .color(MAC_TEXT_PRIMARY),
    )
    .padding([8.0, 16.0])
    .on_press(on_press)
    .style(move |_, status| match status {
        button::Status::Active => s_active,
        button::Status::Hovered => s_hovered,
        button::Status::Pressed => s_pressed,
        button::Status::Disabled => s_disabled,
    })
}

/// Secondary button ("Cancelar", "Fechar", neutral actions) in `#2C2C2E` (hover `#3A3A3C`) with `#FFFFFF` text,
/// radius `8.0`, padding `[8, 16]`.
pub fn secondary_button<'a, Message: Clone + 'a>(
    tokens: &ThemeTokens,
    label: impl text::IntoFragment<'a>,
    on_press: Message,
) -> button::Button<'a, Message> {
    let s_active = ghost_button(tokens, button::Status::Active);
    let s_hovered = ghost_button(tokens, button::Status::Hovered);
    let s_pressed = ghost_button(tokens, button::Status::Pressed);
    let s_disabled = ghost_button(tokens, button::Status::Disabled);
    button(
        text(label)
            .size(13.0)
            .font(ui_font(tokens))
            .color(MAC_TEXT_PRIMARY),
    )
    .padding([8.0, 16.0])
    .on_press(on_press)
    .style(move |_, status| match status {
        button::Status::Active => s_active,
        button::Status::Hovered => s_hovered,
        button::Status::Pressed => s_pressed,
        button::Status::Disabled => s_disabled,
    })
}

/// Strict monochrome capsule badge (`#2C2C2E` background, 1px hairline border, `#D1D1D6` text).
pub fn pill_badge<'a, Message: 'a>(
    tokens: &ThemeTokens,
    label: impl text::IntoFragment<'a>,
) -> Element<'a, Message> {
    let pill_radius = tokens.radii.pill;
    container(
        text(label)
            .size(11.0)
            .font(bold_font(tokens))
            .color(MAC_TEXT_SECONDARY),
    )
    .padding([3.0, 9.0])
    .style(move |_| container::Style {
        background: Some(Background::Color(MAC_SURFACE_HOVER)),
        border: Border {
            color: MAC_BORDER_HAIRLINE,
            width: 1.0,
            radius: pill_radius.into(),
        },
        ..Default::default()
    })
    .into()
}

/// Monochrome progress bar (`#FFFFFF` fill on `#2C2C2E` track).
pub fn progress_bar<'a, Message: 'a>(pct: u32) -> Element<'a, Message> {
    progress_bar_f32(pct as f32)
}

/// Smoothly interpolable monochrome progress bar (`0.0..=100.0`).
pub fn progress_bar_f32<'a, Message: 'a>(pct: f32) -> Element<'a, Message> {
    let scaled = (pct.clamp(0.0, 100.0) * 10.0).round() as u16;
    let rem = 1000u16.saturating_sub(scaled);

    let fill: Element<'a, Message> = if scaled > 0 {
        container(Space::new())
            .width(Length::FillPortion(scaled))
            .height(Length::Fixed(5.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(MAC_TEXT_PRIMARY)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    } else {
        Space::new().width(Length::Fixed(0.0)).into()
    };

    let empty: Element<'a, Message> = if rem > 0 {
        Space::new()
            .width(Length::FillPortion(rem))
            .height(Length::Fixed(5.0))
            .into()
    } else {
        Space::new().width(Length::Fixed(0.0)).into()
    };

    container(
        row![fill, empty]
            .width(Length::Fill)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(5.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(MAC_SURFACE_HOVER)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

/// 1px Hairline Divider (`rgba(255, 255, 255, 0.10)`).
pub fn divider<'a, Message: 'a>() -> Element<'a, Message> {
    container(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(MAC_BORDER_HAIRLINE)),
            ..Default::default()
        })
        .into()
}

/// Shared sidebar container for PenguinDE desktop apps.
pub fn sidebar_panel<'a, Message: 'a>(
    tokens: &'a ThemeTokens,
    content: impl Into<Element<'a, Message>>,
) -> container::Container<'a, Message> {
    container(content)
        .padding(14)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(MAC_SURFACE_PANEL)),
            border: Border {
                color: MAC_BORDER_HAIRLINE,
                width: 1.0,
                radius: tokens.radii.card.into(),
            },
            ..Default::default()
        })
}

/// Shared sidebar navigation item button for PenguinDE desktop apps.
pub fn sidebar_nav_button<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    active: bool,
    on_press: Message,
) -> button::Button<'a, Message> {
    let txt = if active {
        MAC_TEXT_PRIMARY
    } else {
        MAC_TEXT_SECONDARY
    };
    button(content)
        .width(Length::Fill)
        .on_press(on_press)
        .style(move |_, status| button::Style {
            background: if active {
                Some(Background::Color(MAC_SURFACE_ACTIVE))
            } else if matches!(status, button::Status::Hovered) {
                Some(Background::Color(MAC_SURFACE_HOVER))
            } else {
                None
            },
            text_color: txt,
            border: Border {
                color: if active {
                    MAC_BORDER_HOVER
                } else {
                    Color::TRANSPARENT
                },
                width: if active { 1.0 } else { 0.0 },
                radius: 8.0.into(),
            },
            ..Default::default()
        })
}

/// Context menu action row with macOS blue (or danger red) hover highlight.
pub fn context_menu_item<'a, Message: Clone + 'a>(
    tokens: &'a ThemeTokens,
    label: impl text::IntoFragment<'a>,
    danger: bool,
    on_press: Message,
) -> Element<'a, Message> {
    let hover_bg = if danger {
        Color::from_rgb8(215, 62, 58)
    } else {
        MAC_BLUE_NORMAL
    };
    button(
        text(label)
            .size(12.5)
            .font(ui_font(tokens))
            .color(MAC_TEXT_PRIMARY),
    )
    .width(Length::Fill)
    .padding([6, 10])
    .on_press(on_press)
    .style(move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hot {
                Some(Background::Color(hover_bg))
            } else {
                None
            },
            text_color: MAC_TEXT_PRIMARY,
            border: Border {
                radius: 7.0.into(),
                ..Default::default()
            },
            snap: true,
            ..Default::default()
        }
    })
    .into()
}

/// Wraps any element with a styled monochrome tooltip.
pub fn with_tooltip<'a, Message: 'a>(
    tokens: &ThemeTokens,
    content: impl Into<Element<'a, Message>>,
    label: impl text::IntoFragment<'a>,
    position: tooltip::Position,
) -> Element<'a, Message> {
    let tip_style = tooltip_surface(tokens);
    let tip = container(
        text(label)
            .size(11.5)
            .font(ui_font(tokens))
            .color(MAC_TEXT_PRIMARY),
    )
    .padding([4, 8])
    .style(move |_| tip_style);

    tooltip(content, tip, position).gap(6.0).into()
}
