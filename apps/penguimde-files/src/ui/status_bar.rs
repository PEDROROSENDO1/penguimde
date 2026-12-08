use crate::app::{FilesApp, Message};
use crate::ops::file_ops;
use crate::ui::FONT_BOLD;
use crate::ui::theme;
use crate::ui::widgets::icon_element;
use iced::widget::{Space, container, row, text};
use iced::{Alignment, Element, Length, Padding};
use penguimde_ui::icons;

pub fn view(app: &FilesApp) -> Element<'_, Message> {
    let total_size: u64 = app
        .visible_entries()
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.size)
        .sum();
    let selected_size: u64 = app
        .selection
        .iter()
        .filter_map(|path| app.entries.iter().find(|entry| &entry.path == path))
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.size)
        .sum();
    let free = app
        .free_space
        .map(file_ops::format_bytes)
        .unwrap_or_else(|| "—".to_string());

    let mut left = row![
        chip(icons::file(), format!("{} items", app.visible.len())),
        chip(icons::check(), format!("{} selected", app.selection.len())),
        chip(
            icons::file_text(),
            format!("{} total", file_ops::format_bytes(total_size))
        ),
    ]
    .spacing(18)
    .align_y(Alignment::Center);

    if !app.selection.is_empty() {
        left = left.push(chip(
            icons::downloads(),
            format!("{} selected size", file_ops::format_bytes(selected_size)),
        ));
    }

    if !app.filter.is_empty() {
        left = left.push(chip(icons::search(), format!("filter: {}", app.filter)));
    }

    if app.show_hidden {
        left = left.push(chip(icons::eye(), "hidden shown".to_string()));
    }

    if let Some(note) = &app.status_note
        && app
            .toast
            .as_ref()
            .is_some_and(|toast| toast.message == *note)
    {
        left = left.push(chip(icons::warning(), note.clone()));
    }

    let right = row![chip(icons::hard_drive(), format!("{free} free"))].align_y(Alignment::Center);

    container(
        row![left, Space::new().width(Length::Fill), right]
            .align_y(Alignment::Center)
            .padding(Padding {
                top: 0.0,
                right: 14.0,
                bottom: 0.0,
                left: 14.0,
            }),
    )
    .width(Length::Fill)
    .height(Length::Fixed(theme::STATUS_HEIGHT))
    .align_y(Alignment::Center)
    .style(theme::status_bar())
    .into()
}

fn chip<'a>(
    icon: &'static iced::widget::svg::Handle,
    label: impl iced::widget::text::IntoFragment<'a>,
) -> Element<'a, Message> {
    row![
        icon_element(icon, 13.0, theme::TEXT_MUTED),
        text(label)
            .size(11.5)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}
