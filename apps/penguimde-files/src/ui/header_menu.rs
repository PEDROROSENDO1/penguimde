use crate::app::{FilesApp, Message, ViewMode};
use crate::ui::theme;
use crate::ui::widgets::icon_element;
use crate::ui::{FONT, FONT_BOLD};
use iced::widget::{Space, button, column, container, mouse_area, row, stack, text};
use iced::{Alignment, Element, Length, Padding, Vector};
use penguimde_ui::animation::lerp;
use penguimde_ui::{icons, motion_box};

pub fn view(app: &FilesApp) -> Option<Element<'_, Message>> {
    if !app.header_menu {
        return None;
    }

    let mut items = column![].spacing(1).width(Length::Fill);

    items = items
        .push(item(
            icons::list(),
            "List view",
            "Ctrl+1",
            app.view_mode == ViewMode::List,
            Message::SetViewMode(ViewMode::List),
        ))
        .push(item(
            icons::grid_apps(),
            "Grid view",
            "Ctrl+2",
            app.view_mode == ViewMode::Grid,
            Message::SetViewMode(ViewMode::Grid),
        ))
        .push(separator())
        .push(item(
            if app.show_hidden {
                icons::eye_off()
            } else {
                icons::eye()
            },
            "Show hidden files",
            "Ctrl+H",
            app.show_hidden,
            Message::ToggleHidden,
        ))
        .push(separator())
        .push(item(
            icons::refresh(),
            "Refresh",
            "F5",
            false,
            Message::Refresh,
        ));

    let p = app.overlay_anim.eased();
    let menu = motion_box(
        container(items)
            .width(Length::Fixed(252.0))
            .padding(4)
            .style(theme::popover()),
    )
    .scale(lerp(0.94, 1.0, p))
    .offset(Vector::new((1.0 - p) * 10.0, (1.0 - p) * -8.0))
    .anchor(1.0, 0.0);

    let positioned = container(
        column![
            Space::new().height(Length::Fixed(theme::TITLEBAR_HEIGHT + 4.0)),
            row![Space::new().width(Length::Fill), menu].width(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding {
        top: 0.0,
        right: 12.0,
        bottom: 0.0,
        left: 12.0,
    });

    let backdrop = mouse_area(
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::CloseHeaderMenu);

    Some(
        stack![backdrop, positioned]
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    )
}

fn item<'a>(
    icon: &'static iced::widget::svg::Handle,
    label: &'a str,
    shortcut: &'a str,
    active: bool,
    message: Message,
) -> Element<'a, Message> {
    let color = if active {
        theme::ACCENT
    } else {
        theme::TEXT_SECONDARY
    };
    let trailing: Element<'a, Message> = if active {
        icon_element(icons::check(), 12.0, theme::ACCENT)
    } else {
        text(shortcut)
            .size(9.5)
            .font(FONT)
            .color(theme::TEXT_DISABLED)
            .into()
    };

    button(
        row![
            icon_element(icon, 14.0, color),
            text(label)
                .size(12.5)
                .font(if active { FONT_BOLD } else { FONT })
                .color(if active {
                    theme::TEXT
                } else {
                    theme::TEXT_SECONDARY
                }),
            Space::new().width(Length::Fill),
            trailing,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding {
        top: 5.0,
        right: 7.0,
        bottom: 5.0,
        left: 7.0,
    })
    .on_press(message)
    .style(theme::menu_item(false))
    .into()
}

fn separator<'a>() -> Element<'a, Message> {
    container(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .padding(Padding {
            top: 4.0,
            right: 4.0,
            bottom: 4.0,
            left: 4.0,
        })
        .style(|_| container::Style {
            background: Some(iced::Background::Color(theme::BORDER_SOFT)),
            ..Default::default()
        })
        .into()
}
