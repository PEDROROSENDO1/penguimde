pub mod context_menu;
pub mod file_view;
pub mod header_menu;
pub mod modals;
pub mod sidebar;
pub mod status_bar;
pub mod theme;
pub mod titlebar;
pub mod toast;
pub mod toolbar;
pub mod widgets;

use crate::app::{FilesApp, Message};
use iced::widget::{column, container, mouse_area, row, stack};
use iced::{Element, Font, Length, Vector};
use penguimde_ui::animation::lerp;
use penguimde_ui::motion_box;

pub const FONT: Font = Font::with_name("Inter");
pub const FONT_BOLD: Font = Font {
    weight: iced::font::Weight::Semibold,
    ..FONT
};

pub fn view(app: &FilesApp) -> Element<'_, Message> {
    let divider = container(iced::widget::Space::new().width(Length::Fixed(1.0)))
        .width(Length::Fixed(1.0))
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(theme::BORDER)),
            ..Default::default()
        });

    // Folder/view/sort changes ease the listing into place instead of
    // snapping. Scaling from just under 1 avoids reflowing columns while the
    // content settles, and the clip keeps the motion inside the canvas.
    let files_p = app.content_anim.eased();
    let files = motion_box(
        container(file_view::view(app))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .scale(lerp(0.994, 1.0, files_p))
    .offset(Vector::new(0.0, (1.0 - files_p) * 8.0))
    .anchor(0.5, 0.0)
    .clip(true);

    let workspace = row![
        sidebar::view(app),
        divider,
        container(
            column![
                container(files).width(Length::Fill).height(Length::Fill),
                status_bar::view(app),
            ]
            .spacing(0)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::canvas()),
    ]
    .spacing(0)
    .width(Length::Fill)
    .height(Length::Fill);

    let base = container(
        column![titlebar::view(app), workspace]
            .spacing(0)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::window());

    // A global move tracker gives right-click menus accurate window coordinates.
    // No press handler is attached here: row/button/widget events must win.
    let root = mouse_area(base).on_move(Message::CursorMoved);

    let mut layers = stack![root].width(Length::Fill).height(Length::Fill);

    if !app.maximized {
        layers = layers.push(titlebar::resize_handles());
    }
    if let Some(menu) = header_menu::view(app) {
        layers = layers.push(menu);
    }
    if app.context_menu.is_some()
        && let Some(menu) = context_menu::view(app)
    {
        layers = layers.push(menu);
    }
    if let Some(modal) = modals::view(app) {
        layers = layers.push(modal);
    }
    if let Some(toast) = toast::view(app) {
        layers = layers.push(toast);
    }

    layers.into()
}
