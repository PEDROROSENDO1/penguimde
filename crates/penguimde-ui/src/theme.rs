use iced::theme::Palette;
use iced::widget::{button, container, slider, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};
use penguimde_core::theme::ThemeTokens;

// ============================================================================
// Strict macOS Sonoma / Sequoia Monochrome + Classic Blue Palette Constants
// ============================================================================

/// Base Ultra-Dark Background: `#0A0A0C` (`rgb(10, 10, 12)`)
pub const MAC_BG_ULTRA_DARK: Color = Color::from_rgb(10.0 / 255.0, 10.0 / 255.0, 12.0 / 255.0);
/// Pitch Black: `#000000`
pub const MAC_BLACK: Color = Color::BLACK;

/// Dock, Top Bar & Primary Panels: `#141416` (`rgba(20, 20, 22, 0.92)`)
pub const MAC_SURFACE_PANEL: Color =
    Color::from_rgba(20.0 / 255.0, 20.0 / 255.0, 22.0 / 255.0, 0.92);

/// Elevated Cards, Popovers & Modals: `#1C1C1E` (100% opaque, solid)
pub const MAC_SURFACE_POPOVER: Color =
    Color::from_rgb(28.0 / 255.0, 28.0 / 255.0, 30.0 / 255.0);

/// Solid Card / Inactive Workspace Surface: `#1C1C1E`
pub const MAC_SURFACE_CARD: Color = Color::from_rgb(28.0 / 255.0, 28.0 / 255.0, 30.0 / 255.0);

/// Hover Surface / Neutral Selected Items / Secondary Button: `#2C2C2E` (`rgb(44, 44, 46)`)
pub const MAC_SURFACE_HOVER: Color = Color::from_rgb(44.0 / 255.0, 44.0 / 255.0, 46.0 / 255.0);

/// Pressed / Active Neutral Surface: `#3A3A3C` (`rgb(58, 58, 60)`)
pub const MAC_SURFACE_ACTIVE: Color = Color::from_rgb(58.0 / 255.0, 58.0 / 255.0, 60.0 / 255.0);

/// Occupied Workspace Indicator (Mid Gray): `#636366` (`rgb(99, 99, 102)`)
pub const MAC_WORKSPACE_OCCUPIED: Color =
    Color::from_rgb(99.0 / 255.0, 99.0 / 255.0, 102.0 / 255.0);

/// Hairline 1px Border: `rgba(255, 255, 255, 0.10)`
pub const MAC_BORDER_HAIRLINE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.10);

/// Dock Hairline 1px Border: `rgba(255, 255, 255, 0.12)`
pub const MAC_BORDER_DOCK: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.12);

/// Soft Highlight Border (Hover): `rgba(255, 255, 255, 0.18)`
pub const MAC_BORDER_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.18);

/// Subtle Dock Item Hover Background: `rgba(255, 255, 255, 0.08)`
pub const MAC_DOCK_ITEM_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.08);

/// Primary Text & Active Icons: `#FFFFFF`
pub const MAC_TEXT_PRIMARY: Color = Color::WHITE;

/// Secondary Text: `#D1D1D6` (`rgb(209, 209, 214)`)
pub const MAC_TEXT_SECONDARY: Color =
    Color::from_rgb(209.0 / 255.0, 209.0 / 255.0, 214.0 / 255.0);

/// Modal Description / Light Gray Dot: `#AEAEB2` (`rgb(174, 174, 178)`)
pub const MAC_TEXT_DESCRIPTION: Color =
    Color::from_rgb(174.0 / 255.0, 174.0 / 255.0, 178.0 / 255.0);

/// Disabled Text / Discrete Labels: `#8E8E93` (`rgb(142, 142, 147)`)
pub const MAC_TEXT_MUTED: Color = Color::from_rgb(142.0 / 255.0, 142.0 / 255.0, 147.0 / 255.0);

/// Exclusive Primary Action / Confirmation Button Normal: `#007AFF` (`rgb(0, 122, 255)`)
pub const MAC_BLUE_NORMAL: Color = Color::from_rgb(0.0, 122.0 / 255.0, 1.0);

/// Exclusive Primary Action / Confirmation Button Hover: `#0066D6` (`rgb(0, 102, 214)`)
pub const MAC_BLUE_HOVER: Color = Color::from_rgb(0.0, 102.0 / 255.0, 214.0 / 255.0);

/// Exclusive Primary Action / Confirmation Button Pressed: `#0051A8` (`rgb(0, 81, 168)`)
pub const MAC_BLUE_PRESSED: Color = Color::from_rgb(0.0, 81.0 / 255.0, 168.0 / 255.0);

/// Apple Status Green (Battery Charging & Healthy State): `#34C759` (`rgb(52, 199, 89)`)
pub const MAC_GREEN_NORMAL: Color = Color::from_rgb(52.0 / 255.0, 199.0 / 255.0, 89.0 / 255.0);
/// Soft Green Background / Pill Tint: `rgba(52, 199, 89, 0.16)`
pub const MAC_GREEN_SURFACE: Color = Color::from_rgba(52.0 / 255.0, 199.0 / 255.0, 89.0 / 255.0, 0.16);

#[inline]
pub fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgb8(c[0], c[1], c[2])
}

#[inline]
pub fn rgba(c: [u8; 4]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], c[3] as f32 / 255.0)
}

#[inline]
pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// Converts PenguinDE `ThemeTokens` into an `iced::Theme` sharing the strict monochrome + macOS blue palette.
pub fn to_iced_theme(tokens: &ThemeTokens) -> Theme {
    Theme::custom(
        tokens.name.clone(),
        Palette {
            background: MAC_BG_ULTRA_DARK,
            text: MAC_TEXT_PRIMARY,
            primary: MAC_BLUE_NORMAL,
            success: MAC_TEXT_SECONDARY,
            warning: MAC_TEXT_DESCRIPTION,
            danger: MAC_SURFACE_ACTIVE,
        },
    )
}

fn surface_style(
    bg: Color,
    border_color: Color,
    border_width: f32,
    radius: f32,
    shadow: Shadow,
) -> container::Style {
    container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(MAC_TEXT_PRIMARY),
        border: Border {
            color: border_color,
            width: border_width,
            radius: radius.into(),
        },
        shadow,
        snap: true,
    }
}

/// Scales the opacity of a [`container::Style`] (background, text, border, shadow) by `alpha`.
pub fn with_surface_alpha(mut style: container::Style, alpha: f32) -> container::Style {
    let a = alpha.clamp(0.0, 1.0);
    if (a - 1.0).abs() < 0.001 {
        return style;
    }
    if let Some(Background::Color(ref mut c)) = style.background {
        c.a *= a;
    }
    if let Some(ref mut tc) = style.text_color {
        tc.a *= a;
    }
    style.border.color.a *= a;
    style.shadow.color.a *= a;
    style
}

/// Base window container (`#0A0A0C` with 1px hairline border).
pub fn window_surface(tokens: &ThemeTokens) -> container::Style {
    surface_style(
        rgba(tokens.surfaces.window_bg_rgba),
        MAC_BORDER_HAIRLINE,
        1.0,
        tokens.radii.window,
        Shadow::default(),
    )
}

/// Primary floating panel / sheet (`#141416` with 1px hairline border).
pub fn glass_panel(tokens: &ThemeTokens) -> container::Style {
    surface_style(
        MAC_SURFACE_PANEL,
        MAC_BORDER_HAIRLINE,
        1.0,
        tokens.radii.panel,
        Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
    )
}

/// Popover, dropdown menu & elevated card surface (`#1C1C1E`, radius `12.0`, 1px hairline border, sem blur).
pub fn popover_surface(_tokens: &ThemeTokens) -> container::Style {
    surface_style(
        MAC_SURFACE_POPOVER,
        MAC_BORDER_HAIRLINE,
        1.0,
        12.0,
        Shadow::default(),
    )
}

/// macOS Alert / Confirmation Modal Sheet (`#1C1C1E`, radius `14.0`, 1px hairline border).
pub fn modal_surface(_tokens: &ThemeTokens) -> container::Style {
    surface_style(
        MAC_SURFACE_POPOVER,
        MAC_BORDER_DOCK,
        1.0,
        14.0,
        Shadow::default(),
    )
}

/// Standard inner card surface (`#1C1C1E` with 1px hairline border, sem blur).
pub fn card_surface(tokens: &ThemeTokens) -> container::Style {
    surface_style(
        MAC_SURFACE_POPOVER,
        MAC_BORDER_HAIRLINE,
        1.0,
        tokens.radii.card,
        Shadow::default(),
    )
}

/// Elevated neutral surface (`#2C2C2E` with 1px hairline border).
pub fn elevated_surface(tokens: &ThemeTokens) -> container::Style {
    surface_style(
        MAC_SURFACE_HOVER,
        MAC_BORDER_HAIRLINE,
        1.0,
        tokens.radii.card,
        Shadow::default(),
    )
}

/// Top Status Bar surface (`#141416`, `rgba(20, 20, 22, 0.92)`).
pub fn top_bar_surface(_tokens: &ThemeTokens) -> container::Style {
    surface_style(
        MAC_SURFACE_PANEL,
        Color::TRANSPARENT,
        0.0,
        0.0,
        Shadow::default(),
    )
}

/// Floating Dock Pill surface:
/// - Background: `#141416` (`rgba(20, 20, 22, 0.92)`)
/// - Hairline border: `1.0px` (`rgba(255, 255, 255, 0.12)`)
/// - Radius: `20.0` (between `18.0` and `22.0`)
/// - No drop shadow
pub fn dock_surface(_tokens: &ThemeTokens) -> container::Style {
    surface_style(
        MAC_SURFACE_PANEL,
        MAC_BORDER_DOCK,
        1.0,
        20.0,
        Shadow::default(),
    )
}

/// Minimalist monochrome tooltip container above dock icons.
pub fn tooltip_surface(_tokens: &ThemeTokens) -> container::Style {
    surface_style(
        MAC_SURFACE_POPOVER,
        MAC_BORDER_HAIRLINE,
        1.0,
        6.0,
        Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 6.0,
        },
    )
}

/// Dock icon button style: clean transition with subtle background highlight
/// (`rgba(255, 255, 255, 0.08)`) and `border::Radius(12.0)` on hover.
pub fn dock_item_button(_tokens: &ThemeTokens, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered => (
            Some(Background::Color(MAC_DOCK_ITEM_HOVER)),
            MAC_BORDER_HOVER,
        ),
        button::Status::Pressed => (
            Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
            MAC_BORDER_HOVER,
        ),
        _ => (None, Color::TRANSPARENT),
    };

    button::Style {
        background: bg,
        text_color: MAC_TEXT_PRIMARY,
        border: Border {
            color: border_color,
            width: if bg.is_some() { 1.0 } else { 0.0 },
            radius: 12.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

/// Workspace Capsule Pill Button:
/// - Active Workspace: Solid White (`#FFFFFF`) pill with Black (`#000000`) text.
/// - Inactive Workspace: `#1C1C1E` with `#8E8E93` text, changing to `#2C2C2E` and `#FFFFFF` on hover.
pub fn workspace_pill_button(
    active: bool,
    occupied: bool,
    status: button::Status,
) -> button::Style {
    if active {
        return button::Style {
            background: Some(Background::Color(MAC_TEXT_PRIMARY)),
            text_color: MAC_BLACK,
            border: Border {
                color: MAC_TEXT_PRIMARY,
                width: 1.0,
                radius: 999.0.into(),
            },
            snap: true,
            ..Default::default()
        };
    }

    let (bg, txt, border_c) = match status {
        button::Status::Hovered => (MAC_SURFACE_HOVER, MAC_TEXT_PRIMARY, MAC_BORDER_HOVER),
        button::Status::Pressed => (MAC_SURFACE_ACTIVE, MAC_TEXT_PRIMARY, MAC_BORDER_HOVER),
        _ => (
            MAC_SURFACE_CARD,
            if occupied {
                MAC_TEXT_SECONDARY
            } else {
                MAC_TEXT_MUTED
            },
            MAC_BORDER_HAIRLINE,
        ),
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: txt,
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 999.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

/// Dropdown / Popover menu item button (`border::Radius(6.0)`, lights up in `#2C2C2E` on hover).
pub fn menu_item_button(_tokens: &ThemeTokens, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Some(Background::Color(MAC_SURFACE_HOVER)),
        button::Status::Pressed => Some(Background::Color(MAC_SURFACE_ACTIVE)),
        _ => None,
    };

    button::Style {
        background: bg,
        text_color: MAC_TEXT_PRIMARY,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 6.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

/// Primary Confirmation / Action Button (EXCLUSIVE use of macOS Classic Blue):
/// - Normal: `#007AFF` (`rgb(0, 122, 255)`)
/// - Hover: `#0066D6` (`rgb(0, 102, 214)`)
/// - Pressed: `#0051A8` (`rgb(0, 81, 168)`)
/// - Text: `#FFFFFF` Semibold/Bold
/// - Radius: `8.0`
pub fn primary_button(_tokens: &ThemeTokens, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => MAC_BLUE_HOVER,
        button::Status::Pressed => MAC_BLUE_PRESSED,
        button::Status::Disabled => with_alpha(MAC_BLUE_NORMAL, 0.40),
        button::Status::Active => MAC_BLUE_NORMAL,
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: MAC_TEXT_PRIMARY,
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            width: 1.0,
            radius: 8.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

/// Secondary Button ("Cancelar", "Fechar", neutral actions):
/// - Normal: `#2C2C2E` (`rgb(44, 44, 46)`)
/// - Hover: `#3A3A3C` (`rgb(58, 58, 60)`)
/// - Pressed: `#3A3A3C`
/// - Text: `#FFFFFF`
/// - Radius: `8.0`
pub fn ghost_button(_tokens: &ThemeTokens, status: button::Status) -> button::Style {
    let (bg, border_c) = match status {
        button::Status::Hovered => (MAC_SURFACE_ACTIVE, MAC_BORDER_HOVER),
        button::Status::Pressed => (MAC_SURFACE_ACTIVE, MAC_BORDER_HOVER),
        _ => (MAC_SURFACE_HOVER, MAC_BORDER_HAIRLINE),
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: MAC_TEXT_PRIMARY,
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 8.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

/// Strict monochrome text input (`#1C1C1E` background, 1px hairline border, `#FFFFFF` focus highlight).
pub fn styled_input(_tokens: &ThemeTokens, status: text_input::Status) -> text_input::Style {
    let (border_color, bg_color) = match status {
        text_input::Status::Focused { .. } => (MAC_BORDER_HOVER, MAC_SURFACE_HOVER),
        text_input::Status::Hovered => (MAC_BORDER_HOVER, MAC_SURFACE_CARD),
        _ => (MAC_BORDER_HAIRLINE, MAC_SURFACE_CARD),
    };

    text_input::Style {
        background: Background::Color(bg_color),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: MAC_TEXT_MUTED,
        placeholder: MAC_TEXT_MUTED,
        value: MAC_TEXT_PRIMARY,
        selection: MAC_SURFACE_ACTIVE,
    }
}

/// Apple Launchpad / Spotlight frosted glass search capsule with animated `alpha` (`0.0..=1.0`).
pub fn launchpad_search_input(
    _tokens: &ThemeTokens,
    status: text_input::Status,
    alpha: f32,
) -> text_input::Style {
    let a = alpha.clamp(0.0, 1.0);
    let (border_color, bg_color) = match status {
        text_input::Status::Focused { .. } => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.24 * a),
            Color::from_rgba(1.0, 1.0, 1.0, 0.13 * a),
        ),
        text_input::Status::Hovered => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.19 * a),
            Color::from_rgba(1.0, 1.0, 1.0, 0.105 * a),
        ),
        _ => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.14 * a),
            Color::from_rgba(1.0, 1.0, 1.0, 0.08 * a),
        ),
    };

    text_input::Style {
        background: Background::Color(bg_color),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 12.0.into(),
        },
        icon: with_alpha(MAC_TEXT_DESCRIPTION, a),
        placeholder: Color::from_rgba(235.0 / 255.0, 235.0 / 255.0, 245.0 / 255.0, 0.56 * a),
        value: with_alpha(MAC_TEXT_PRIMARY, a),
        selection: Color::from_rgba(0.0, 122.0 / 255.0, 1.0, 0.42 * a),
    }
}

/// Strict monochrome macOS slider (White active fill, `#2C2C2E` track, crisp white circular knob).
pub fn styled_slider(_tokens: &ThemeTokens, status: slider::Status) -> slider::Style {
    let handle_radius = match status {
        slider::Status::Hovered | slider::Status::Dragged => 7.5,
        slider::Status::Active => 6.5,
    };

    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(MAC_TEXT_PRIMARY),
                Background::Color(MAC_SURFACE_HOVER),
            ),
            width: 4.0,
            border: Border {
                color: MAC_BORDER_HAIRLINE,
                width: 0.5,
                radius: 999.0.into(),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: handle_radius,
            },
            background: Background::Color(MAC_TEXT_PRIMARY),
            border_width: 1.0,
            border_color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
        },
    }
}

/// Overview 16:9 workspace stage frame (crisp hairline border, subtle dark scrim, zero blur-costly SDF shadow).
pub fn overview_stage_surface(is_drop_target: bool) -> container::Style {
    let border_color = if is_drop_target {
        MAC_BLUE_NORMAL
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.14)
    };
    container::Style {
        background: Some(Background::Color(Color::from_rgba8(14, 15, 20, 0.72))),
        border: Border {
            color: border_color,
            width: if is_drop_target { 2.5 } else { 1.0 },
            radius: 18.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
        ..Default::default()
    }
}

/// GNOME-style Overview app window preview frame with subtle app-tinted frosted glass and luminous focus/hover border.
pub fn overview_window_surface(
    tint_rgb: Color,
    focused: bool,
    hovered: bool,
    ghost_dimmed: bool,
) -> container::Style {
    let alpha_mul = if ghost_dimmed { 0.28 } else { 1.0 };
    let tint_mix = if hovered { 0.24 } else if focused { 0.18 } else { 0.12 };
    let base_r = 22.0 / 255.0;
    let base_g = 23.0 / 255.0;
    let base_b = 28.0 / 255.0;
    let bg = Color::from_rgba(
        base_r + (tint_rgb.r - base_r) * tint_mix,
        base_g + (tint_rgb.g - base_g) * tint_mix,
        base_b + (tint_rgb.b - base_b) * tint_mix,
        0.90 * alpha_mul,
    );
    let (border_color, border_w) = if hovered {
        (Color::from_rgba(1.0, 1.0, 1.0, 0.72 * alpha_mul), 1.75)
    } else if focused {
        (Color::from_rgba(1.0, 1.0, 1.0, 0.38 * alpha_mul), 1.5)
    } else {
        (Color::from_rgba(1.0, 1.0, 1.0, 0.13 * alpha_mul), 1.0)
    };
    container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(with_alpha(MAC_TEXT_PRIMARY, alpha_mul)),
        border: Border {
            color: border_color,
            width: border_w,
            radius: 14.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Minimalist circular hover close button for Overview window previews.
pub fn overview_close_button(status: button::Status) -> button::Style {
    let (bg, border_c) = match status {
        button::Status::Hovered => (
            Color::from_rgba8(224, 72, 66, 0.96),
            Color::from_rgba(1.0, 1.0, 1.0, 0.35),
        ),
        button::Status::Pressed => (
            Color::from_rgba8(192, 54, 48, 0.98),
            Color::from_rgba(1.0, 1.0, 1.0, 0.45),
        ),
        _ => (
            Color::from_rgba8(34, 34, 38, 0.92),
            Color::from_rgba(1.0, 1.0, 1.0, 0.22),
        ),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: MAC_TEXT_PRIMARY,
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 999.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}
