use crate::app::{FilesApp, Message};
use crate::ops::file_ops;
use crate::ui::theme;
use crate::ui::widgets::{hairline, icon_element, plain_icon_button, section_label};
use crate::ui::{FONT, FONT_BOLD};
use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Length, Padding};
use penguimde_ui::icons;
use std::path::PathBuf;

pub fn view(app: &FilesApp) -> Element<'_, Message> {
    let home = file_ops::home_dir();
    let places = [
        ("Home", home.clone(), icons::home()),
        ("Desktop", home.join("Desktop"), icons::desktop()),
        ("Documents", home.join("Documents"), icons::documents()),
        ("Downloads", home.join("Downloads"), icons::downloads()),
        ("Pictures", home.join("Pictures"), icons::pictures()),
        ("Videos", home.join("Videos"), icons::videos()),
        ("Trash", file_ops::trash_dir(), icons::trash()),
    ];

    let mut content = column![].spacing(0).width(Length::Fill);
    content = content.push(section_label("Places"));
    for (label, path, icon) in places {
        content = content.push(nav_item(app, label, path, icon));
    }

    content = content.push(Space::new().height(Length::Fixed(4.0)));
    content = content.push(hairline());
    content = content.push(
        row![
            section_label("Devices"),
            Space::new().width(Length::Fill),
            plain_icon_button(icons::refresh(), 11.0, Message::Refresh),
        ]
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 0.0,
            right: 6.0,
            bottom: 0.0,
            left: 0.0,
        }),
    );
    for mount in &app.mounts {
        content = content.push(mount_item(app, mount));
    }

    content = content.push(Space::new().height(Length::Fixed(4.0)));
    content = content.push(hairline());
    content = content.push(section_label("Pinned"));
    if app.pins.is_empty() {
        content = content.push(
            container(
                text("No pinned folders")
                    .size(11.0)
                    .font(FONT)
                    .color(theme::TEXT_MUTED),
            )
            .padding([3, 12]),
        );
    } else {
        for path in &app.pins {
            content = content.push(pin_item(app, path.clone()));
        }
    }
    content = content.push(pin_current_button());

    let free = app
        .free_space
        .map(file_ops::format_bytes)
        .unwrap_or_else(|| "—".to_string());
    let footer = container(
        column![
            row![
                icon_element(icons::hard_drive(), 12.0, theme::TEXT_MUTED),
                text("Free space")
                    .size(11.5)
                    .font(FONT)
                    .color(theme::TEXT_MUTED),
                Space::new().width(Length::Fill),
                text(free)
                    .size(11.5)
                    .font(FONT_BOLD)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .width(Length::Fill),
    )
    .padding(Padding {
        top: 8.0,
        right: 12.0,
        bottom: 8.0,
        left: 12.0,
    })
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(iced::Background::Color(theme::BG_SIDEBAR)),
        border: iced::Border::default(),
        ..Default::default()
    });

    container(
        column![
            scrollable(content)
                .height(Length::Fill)
                .style(theme::scrollable_style),
            hairline(),
            footer,
        ]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fixed(theme::SIDEBAR_WIDTH))
    .height(Length::Fill)
    .style(theme::sidebar())
    .into()
}

fn nav_item<'a>(
    app: &'a FilesApp,
    label: &'a str,
    path: PathBuf,
    icon: &'static iced::widget::svg::Handle,
) -> Element<'a, Message> {
    let active = app.cwd == path;
    let color = if active {
        theme::ACCENT
    } else {
        theme::TEXT_SECONDARY
    };
    button(
        row![
            icon_element(icon, 16.0, color),
            text(label)
                .size(12.5)
                .font(if active { FONT_BOLD } else { FONT })
                .color(if active {
                    theme::TEXT
                } else {
                    theme::TEXT_SECONDARY
                }),
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 10])
    .on_press(Message::Navigate(path))
    .style(theme::nav_button(active))
    .into()
}

fn mount_item<'a>(app: &'a FilesApp, mount: &'a file_ops::MountEntry) -> Element<'a, Message> {
    let active = app.cwd == mount.path;
    let label = crate::ui::widgets::elide(&format!("{}  ·  {}", mount.label, mount.fstype), 24);
    button(
        row![
            icon_element(
                icons::hard_drive(),
                15.0,
                if active {
                    theme::ACCENT
                } else {
                    theme::TEXT_MUTED
                },
            ),
            text(label)
                .size(12.0)
                .font(if active { FONT_BOLD } else { FONT })
                .color(if active {
                    theme::TEXT
                } else {
                    theme::TEXT_SECONDARY
                }),
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 10])
    .on_press(Message::Navigate(mount.path.clone()))
    .style(theme::nav_button(active))
    .into()
}

fn pin_item<'a>(app: &'a FilesApp, path: PathBuf) -> Element<'a, Message> {
    let active = app.cwd == path;
    let label = crate::ui::widgets::elide(
        &path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
        22,
    );
    let pin_path = path.clone();
    row![
        button(
            row![
                icon_element(
                    icons::pin(),
                    14.0,
                    if active {
                        theme::ACCENT
                    } else {
                        theme::TEXT_MUTED
                    },
                ),
                text(label).size(12.0).font(FONT).color(if active {
                    theme::TEXT
                } else {
                    theme::TEXT_SECONDARY
                }),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([6, 10])
        .on_press(Message::Navigate(path))
        .style(theme::nav_button(active)),
        crate::ui::widgets::plain_icon_button(icons::close(), 10.0, Message::Unpin(pin_path)),
    ]
    .align_y(Alignment::Center)
    .into()
}

fn pin_current_button<'a>() -> Element<'a, Message> {
    button(
        row![
            icon_element(icons::plus(), 14.0, theme::TEXT_MUTED),
            text("Pin current folder")
                .size(11.5)
                .font(FONT)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 10])
    .on_press(Message::PinCurrent)
    .style(theme::nav_button(false))
    .into()
}
