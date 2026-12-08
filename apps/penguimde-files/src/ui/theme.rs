//! Dense, egui-inspired slate theme used by PenguinDE Files.
//!
//! The file manager deliberately uses its own palette instead of the shell's
//! macOS glass tokens: a file browser needs flatter surfaces, tighter rows and
//! a higher-contrast selection colour to remain readable at high density.

use iced::theme::Palette;
use iced::widget::{button, container, scrollable, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

pub const BG_WINDOW: Color = Color::from_rgb(0.086, 0.090, 0.098); // #16191A
pub const BG_SIDEBAR: Color = Color::from_rgb(0.086, 0.094, 0.114); // #16181D
pub const BG_CANVAS: Color = Color::from_rgb(0.117, 0.125, 0.157); // #1E2028
pub const BG_TOOLBAR: Color = Color::from_rgb(0.086, 0.094, 0.114); // #16181D
pub const BG_HOVER: Color = Color::from_rgb(0.157, 0.173, 0.204); // #282C34
pub const BG_ACTIVE: Color = Color::from_rgb(0.184, 0.204, 0.243); // #2F3440
pub const BG_SELECTED: Color = Color::from_rgba(74.0 / 255.0, 158.0 / 255.0, 1.0, 0.14);
pub const BG_SELECTED_STRONG: Color = Color::from_rgba(74.0 / 255.0, 158.0 / 255.0, 1.0, 0.22);
pub const BG_INPUT: Color = Color::from_rgb(0.102, 0.110, 0.137); // #1A1C23

pub const BORDER: Color = Color::from_rgb(0.180, 0.200, 0.239); // #2E333D
pub const BORDER_SOFT: Color = Color::from_rgb(0.137, 0.153, 0.180); // #23272E
pub const BORDER_FOCUS: Color = Color::from_rgb(0.290, 0.620, 1.0); // #4A9EFF

pub const TEXT: Color = Color::from_rgb(0.902, 0.918, 0.949); // #E6EAF2
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.702, 0.741, 0.804); // #B3BDCD
pub const TEXT_MUTED: Color = Color::from_rgb(0.482, 0.529, 0.608); // #7B879B
pub const TEXT_DISABLED: Color = Color::from_rgb(0.365, 0.400, 0.463); // #5D6676

pub const ACCENT: Color = Color::from_rgb(0.290, 0.620, 1.0); // #4A9EFF
pub const ACCENT_HOVER: Color = Color::from_rgb(0.420, 0.690, 1.0); // #6BB0FF
pub const ACCENT_PRESSED: Color = Color::from_rgb(0.196, 0.514, 0.902); // #3283E6
pub const ACCENT_TEXT: Color = Color::from_rgb(0.035, 0.067, 0.118);

pub const SUCCESS: Color = Color::from_rgb(0.263, 0.773, 0.620); // #43C59E
pub const WARNING: Color = Color::from_rgb(0.961, 0.694, 0.298); // #F5B14C
pub const DANGER: Color = Color::from_rgb(0.949, 0.427, 0.427); // #F26D6D
pub const DANGER_HOVER: Color = Color::from_rgb(0.996, 0.545, 0.545);

pub const ROW_HEIGHT: f32 = 34.0;
pub const HEADER_HEIGHT: f32 = 30.0;
pub const TITLEBAR_HEIGHT: f32 = 48.0;
pub const STATUS_HEIGHT: f32 = 32.0;
pub const SIDEBAR_WIDTH: f32 = 216.0;
pub const RADIUS: f32 = 6.0;

pub fn app_theme() -> Theme {
    Theme::custom(
        "PenguinDE Files Slate",
        Palette {
            background: BG_CANVAS,
            text: TEXT,
            primary: ACCENT,
            success: SUCCESS,
            warning: WARNING,
            danger: DANGER,
        },
    )
}

#[inline]
pub fn border(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

#[inline]
pub fn window() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(BG_WINDOW)),
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn sidebar() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        border: Border {
            color: BORDER,
            width: 0.0,
            radius: 0.0.into(),
        },
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn titlebar() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(BG_WINDOW)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn canvas() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(BG_CANVAS)),
        text_color: Some(TEXT),
        ..Default::default()
    }
}

pub fn status_bar() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        // No border: a full-width bottom hairline reads as an unwanted edge at
        // the bottom of the window. The background change already separates it.
        border: Border::default(),
        text_color: Some(TEXT_SECONDARY),
        ..Default::default()
    }
}

pub fn header_row() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(BG_TOOLBAR)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(TEXT_MUTED),
        ..Default::default()
    }
}

pub fn popover() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.118, 0.129, 0.157))),
        border: border(BORDER, 1.0, 8.0),
        text_color: Some(TEXT),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

pub fn modal() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.118, 0.129, 0.157))),
        border: border(BORDER, 1.0, 10.0),
        text_color: Some(TEXT),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.62),
            offset: Vector::new(0.0, 14.0),
            blur_radius: 36.0,
        },
        ..Default::default()
    }
}

/// Modal dimmer whose opacity follows an entrance animation (`0.0..=1.0`).
pub fn backdrop_with_alpha(alpha: f32) -> impl Fn(&Theme) -> container::Style {
    let alpha = alpha.clamp(0.0, 1.0);
    move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.0,
            0.0,
            0.0,
            0.55 * alpha,
        ))),
        ..Default::default()
    }
}

/// Multiplies a colour's alpha, for fade-in/out of text and surfaces.
#[inline]
pub fn fade(color: Color, alpha: f32) -> Color {
    Color {
        a: (color.a * alpha.clamp(0.0, 1.0)).clamp(0.0, 1.0),
        ..color
    }
}

pub fn icon_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg, border_color) = match status {
            button::Status::Hovered => (Some(BG_HOVER), TEXT, BORDER),
            button::Status::Pressed => (Some(BG_ACTIVE), TEXT, BORDER_FOCUS),
            button::Status::Disabled => (None, TEXT_DISABLED, Color::TRANSPARENT),
            button::Status::Active if active => (Some(BG_SELECTED_STRONG), ACCENT, BORDER_FOCUS),
            button::Status::Active => (None, TEXT_SECONDARY, Color::TRANSPARENT),
        };
        button::Style {
            background: bg.map(Background::Color),
            text_color: fg,
            border: border(border_color, 1.0, RADIUS),
            ..Default::default()
        }
    }
}

pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg, bc) = match status {
            button::Status::Hovered if !active => (Some(BG_HOVER), TEXT, Color::TRANSPARENT),
            button::Status::Pressed if !active => (Some(BG_ACTIVE), TEXT, BORDER_SOFT),
            _ if active => (
                Some(BG_SELECTED),
                ACCENT,
                Color::from_rgba(74.0 / 255.0, 158.0 / 255.0, 1.0, 0.35),
            ),
            _ => (None, TEXT_SECONDARY, Color::TRANSPARENT),
        };
        button::Style {
            background: bg.map(Background::Color),
            text_color: fg,
            border: border(bc, if active { 1.0 } else { 0.0 }, 5.0),
            ..Default::default()
        }
    }
}

pub fn row(
    selected: bool,
    focused: bool,
    cut: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, bc) = if selected {
            match status {
                button::Status::Hovered => (BG_SELECTED_STRONG, ACCENT),
                _ => (
                    BG_SELECTED,
                    if focused { ACCENT } else { Color::TRANSPARENT },
                ),
            }
        } else {
            match status {
                button::Status::Hovered => (BG_HOVER, Color::TRANSPARENT),
                button::Status::Pressed => (BG_ACTIVE, Color::TRANSPARENT),
                _ => (Color::TRANSPARENT, Color::TRANSPARENT),
            }
        };

        button::Style {
            background: if bg.a > 0.0 {
                Some(Background::Color(bg))
            } else {
                None
            },
            text_color: if cut { TEXT_DISABLED } else { TEXT },
            border: border(bc, if selected && focused { 1.0 } else { 0.0 }, 4.0),
            ..Default::default()
        }
    }
}

pub fn menu_item(danger: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hot {
                Some(Background::Color(if danger {
                    Color::from_rgba(0.949, 0.427, 0.427, 0.18)
                } else {
                    BG_HOVER
                }))
            } else {
                None
            },
            text_color: if danger {
                DANGER
            } else if hot {
                TEXT
            } else {
                TEXT_SECONDARY
            },
            border: border(Color::TRANSPARENT, 0.0, 4.0),
            ..Default::default()
        }
    }
}

pub fn header_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hovered {
                Some(Background::Color(BG_HOVER))
            } else {
                None
            },
            text_color: if active {
                TEXT
            } else if hovered {
                TEXT_SECONDARY
            } else {
                TEXT_MUTED
            },
            border: border(Color::TRANSPARENT, 0.0, 3.0),
            ..Default::default()
        }
    }
}

pub fn breadcrumb_segment(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hovered {
                Some(Background::Color(BG_HOVER))
            } else if active {
                Some(Background::Color(BG_ACTIVE))
            } else {
                None
            },
            text_color: if active { TEXT } else { TEXT_SECONDARY },
            border: border(Color::TRANSPARENT, 0.0, 4.0),
            ..Default::default()
        }
    }
}

pub fn accent_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => ACCENT_HOVER,
        button::Status::Pressed => ACCENT_PRESSED,
        button::Status::Disabled => Color::from_rgba(0.290, 0.620, 1.0, 0.35),
        button::Status::Active => ACCENT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: ACCENT_TEXT,
        border: border(Color::from_rgba(1.0, 1.0, 1.0, 0.12), 1.0, RADIUS),
        ..Default::default()
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, bc, fg) = match status {
        button::Status::Hovered => (BG_HOVER, BORDER, TEXT),
        button::Status::Pressed => (BG_ACTIVE, BORDER_FOCUS, TEXT),
        button::Status::Disabled => (BG_INPUT, BORDER_SOFT, TEXT_DISABLED),
        button::Status::Active => (BG_ACTIVE, BORDER, TEXT),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: border(bc, 1.0, RADIUS),
        ..Default::default()
    }
}

pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => DANGER_HOVER,
        button::Status::Pressed => Color::from_rgb(0.820, 0.290, 0.290),
        button::Status::Disabled => Color::from_rgba(0.949, 0.427, 0.427, 0.35),
        button::Status::Active => DANGER,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::from_rgb(0.10, 0.06, 0.06),
        border: border(Color::from_rgba(1.0, 1.0, 1.0, 0.10), 1.0, RADIUS),
        ..Default::default()
    }
}

pub fn text_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let (bg, bc) = match status {
        text_input::Status::Focused { .. } => (BG_INPUT, BORDER_FOCUS),
        text_input::Status::Hovered => (BG_INPUT, BORDER),
        text_input::Status::Disabled => (BG_SIDEBAR, BORDER_SOFT),
        text_input::Status::Active => (BG_INPUT, BORDER),
    };
    text_input::Style {
        background: Background::Color(bg),
        border: border(bc, 1.0, 5.0),
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT,
        selection: Color::from_rgba(0.290, 0.620, 1.0, 0.35),
    }
}

/// Floating notification card: deep translucent slate, a hairline tinted by
/// the toast kind, and a soft ambient shadow that lifts it off the file list.
pub fn toast_card(kind: ToastKind, alpha: f32) -> impl Fn(&Theme) -> container::Style {
    let alpha = alpha.clamp(0.0, 1.0);
    let accent = kind.accent();
    move |_| container::Style {
        background: Some(Background::Color(fade(
            Color::from_rgb(0.102, 0.114, 0.141),
            alpha,
        ))),
        border: border(fade(accent, 0.42 * alpha), 1.0, 11.0),
        text_color: Some(fade(TEXT, alpha)),
        shadow: Shadow {
            color: fade(Color::from_rgba(0.0, 0.0, 0.0, 0.55), alpha),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 30.0,
        },
        ..Default::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

impl ToastKind {
    pub fn accent(self) -> Color {
        match self {
            Self::Info => ACCENT,
            Self::Success => SUCCESS,
            Self::Warning => WARNING,
            Self::Error => DANGER,
        }
    }
}

pub fn scrollable_style(_theme: &Theme, _status: scrollable::Status) -> scrollable::Style {
    let rail = scrollable::Rail {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.025))),
        border: border(Color::TRANSPARENT, 0.0, 999.0),
        scroller: scrollable::Scroller {
            background: Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.16)),
            border: border(Color::TRANSPARENT, 0.0, 999.0),
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(BG_ACTIVE),
            border: border(BORDER, 1.0, 999.0),
            shadow: Shadow::default(),
            icon: TEXT_SECONDARY,
        },
    }
}
