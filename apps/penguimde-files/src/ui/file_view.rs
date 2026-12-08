use crate::app::{FilesApp, Message, SortKey, ViewMode};
use crate::ui::theme;
use crate::ui::widgets::{icon_element, plain_icon_button};
use crate::ui::{FONT, FONT_BOLD};
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, Element, Length, Padding};
use penguimde_ui::icons;

const SIZE_WIDTH: f32 = 88.0;
const MODIFIED_WIDTH: f32 = 152.0;
const KIND_WIDTH: f32 = 120.0;
const GRID_CELL_HEIGHT: f32 = 82.0;
const GRID_GAP: f32 = 6.0;
const LIST_NAME_ICON: f32 = 22.0;
const GRID_NAME_ICON: f32 = 64.0;

fn content_width(app: &FilesApp) -> f32 {
    (app.window_size.width - theme::SIDEBAR_WIDTH - 1.0).max(240.0)
}

fn list_name_width(app: &FilesApp) -> f32 {
    let fixed = SIZE_WIDTH + MODIFIED_WIDTH + KIND_WIDTH;
    (content_width(app) - fixed - 20.0).max(120.0)
}

fn list_name_chars(app: &FilesApp) -> usize {
    let name_px = (list_name_width(app) - LIST_NAME_ICON - 28.0).max(60.0);
    ((name_px / 7.5) as usize).clamp(10, 72)
}

fn grid_name_chars(app: &FilesApp) -> usize {
    let columns = app.grid_columns().max(1) as f32;
    let inner = (content_width(app) - (GRID_GAP * 2.0) - 4.0).max(120.0);
    let cell = ((inner - GRID_GAP * (columns - 1.0)) / columns).max(102.0);
    (((cell - 12.0) / 7.2) as usize).clamp(8, 32)
}

pub fn view(app: &FilesApp) -> Element<'_, Message> {
    let body: Element<'_, Message> = if app.loading {
        centered_state(
            icons::refresh(),
            "Reading folder…",
            "Please wait while the directory is indexed.",
            false,
        )
    } else if app.visible.is_empty() {
        if app.filter.is_empty() {
            centered_state(
                icons::folder(),
                "This folder is empty",
                "Drop files here, create a folder, or paste from the clipboard.",
                true,
            )
        } else {
            centered_state(
                icons::search(),
                "No matching files",
                "Try a shorter search term or clear the filter.",
                false,
            )
        }
    } else {
        match app.view_mode {
            ViewMode::List => list_body(app),
            ViewMode::Grid => grid_body(app),
        }
    };

    let mut content = column![]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill);
    if app.view_mode == ViewMode::List {
        content = content.push(list_header(app));
    }
    content = content.push(
        scrollable(body)
            .id("files-scroll")
            .height(Length::Fill)
            .style(theme::scrollable_style),
    );

    mouse_area(
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::canvas()),
    )
    .on_right_press(Message::BackgroundRightClicked)
    .on_press(Message::ClearSelection)
    .into()
}

fn list_header(app: &FilesApp) -> Element<'_, Message> {
    let name = sort_header(
        app,
        SortKey::Name,
        "Name",
        Length::Fixed(list_name_width(app)),
        Alignment::Start,
        LIST_NAME_ICON + 8.0,
    );
    let size = sort_header(
        app,
        SortKey::Size,
        "Size",
        Length::Fixed(SIZE_WIDTH),
        Alignment::Center,
        0.0,
    );
    let modified = sort_header(
        app,
        SortKey::Modified,
        "Modified",
        Length::Fixed(MODIFIED_WIDTH),
        Alignment::Center,
        0.0,
    );
    let kind = sort_header(
        app,
        SortKey::Kind,
        "Type",
        Length::Fixed(KIND_WIDTH),
        Alignment::Center,
        0.0,
    );

    container(
        row![name, size, modified, kind]
            .spacing(0)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .padding(Padding {
                top: 0.0,
                right: 10.0,
                bottom: 0.0,
                left: 10.0,
            }),
    )
    .width(Length::Fill)
    .height(Length::Fixed(theme::HEADER_HEIGHT))
    .style(theme::header_row())
    .into()
}

fn sort_header<'a>(
    app: &'a FilesApp,
    key: SortKey,
    label: &'a str,
    width: Length,
    align: Alignment,
    indent: f32,
) -> Element<'a, Message> {
    let active = app.sort == key;
    let arrow = if active {
        if app.sort_ascending { " ↑" } else { " ↓" }
    } else {
        ""
    };
    button(
        container(
            text(format!("{label}{arrow}"))
                .size(11.0)
                .font(FONT_BOLD)
                .color(if active {
                    theme::TEXT
                } else {
                    theme::TEXT_MUTED
                })
                .width(Length::Fill)
                .align_x(align),
        )
        .width(Length::Fill)
        .height(Length::Fixed(theme::HEADER_HEIGHT))
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: indent,
        }),
    )
    .width(width)
    .height(Length::Fixed(theme::HEADER_HEIGHT))
    .padding([0, 0])
    .on_press(Message::SortBy(key))
    .style(theme::header_button(active))
    .into()
}

fn list_body(app: &FilesApp) -> Element<'_, Message> {
    let mut list = column![].spacing(0).width(Length::Fill);
    for (index, entry) in app.visible_entries().enumerate() {
        list = list.push(list_row(app, index, entry));
    }
    list.into()
}

fn list_row<'a>(
    app: &'a FilesApp,
    index: usize,
    entry: &'a crate::ops::file_ops::FileEntry,
) -> Element<'a, Message> {
    let selected = app.selection.contains(&entry.path);
    let focused = app.focused.as_ref().is_some_and(|path| path == &entry.path);
    let cut = app.is_cut(&entry.path);
    let icon = icon_for(entry);
    let icon_color = if cut {
        theme::TEXT_DISABLED
    } else if entry.is_dir {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    };
    let name_color = if cut {
        theme::TEXT_DISABLED
    } else if entry.is_dir {
        theme::TEXT
    } else {
        theme::TEXT_SECONDARY
    };
    let meta_color = if cut {
        theme::TEXT_DISABLED
    } else {
        theme::TEXT_MUTED
    };

    let name = row![
        icon_element(icon, LIST_NAME_ICON, icon_color),
        text(crate::ui::widgets::elide(&entry.name, list_name_chars(app),))
            .size(13.0)
            .font(if entry.is_dir { FONT_BOLD } else { FONT })
            .color(name_color)
            .width(Length::Fill)
            .wrapping(iced::widget::text::Wrapping::None),
        if entry.is_symlink {
            icon_element(icons::external_link(), 10.0, meta_color)
        } else {
            Space::new().width(Length::Fixed(0.0)).into()
        },
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fixed(list_name_width(app)));

    let row_content = row![
        name,
        cell(
            entry.size_label.as_str(),
            SIZE_WIDTH,
            Alignment::Center,
            meta_color,
            false,
        ),
        cell(
            &entry.modified_label,
            MODIFIED_WIDTH,
            Alignment::Center,
            meta_color,
            false,
        ),
        cell(
            &entry.kind_label,
            KIND_WIDTH,
            Alignment::Center,
            meta_color,
            false,
        ),
    ]
    .spacing(0)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .padding(Padding {
        top: 0.0,
        right: 10.0,
        bottom: 0.0,
        left: 10.0,
    });

    let row_button = button(row_content)
        .width(Length::Fill)
        .height(Length::Fixed(theme::ROW_HEIGHT))
        .padding([0, 0])
        .on_press(Message::RowClicked(index))
        .style(theme::row(selected, focused, cut));

    row_mouse_area(row_button.into(), index, entry)
}

fn cell<'a>(
    value: &'a str,
    width: f32,
    align: Alignment,
    color: iced::Color,
    mono: bool,
) -> Element<'a, Message> {
    container(
        text(value)
            .size(11.5)
            .font(if mono { FONT_BOLD } else { FONT })
            .color(color)
            .width(Length::Fill)
            .align_x(align)
            .wrapping(iced::widget::text::Wrapping::None),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(theme::ROW_HEIGHT))
    .align_x(align)
    .align_y(Alignment::Center)
    .into()
}

fn row_mouse_area<'a>(
    content: Element<'a, Message>,
    index: usize,
    _entry: &crate::ops::file_ops::FileEntry,
) -> Element<'a, Message> {
    // Double-clicks are detected in `FilesApp::update` from consecutive
    // `RowClicked` messages: wrapping a `button` in `on_double_click` does not
    // work because the button captures the press/release pair first.
    mouse_area(content)
        .on_right_press(Message::RowRightClicked(index))
        .into()
}

fn grid_body(app: &FilesApp) -> Element<'_, Message> {
    let columns = app.grid_columns();
    let entries: Vec<(usize, &crate::ops::file_ops::FileEntry)> =
        app.visible_entries().enumerate().collect();
    let mut grid = column![]
        .spacing(GRID_GAP)
        .padding(Padding {
            top: GRID_GAP,
            right: GRID_GAP + 2.0,
            bottom: GRID_GAP,
            left: GRID_GAP,
        })
        .width(Length::Fill);

    for chunk in entries.chunks(columns) {
        let mut line = row![].spacing(GRID_GAP).width(Length::Fill);
        for (index, entry) in chunk {
            line = line.push(grid_cell(app, *index, entry));
        }
        for _ in chunk.len()..columns {
            line = line.push(
                Space::new()
                    .width(Length::FillPortion(1))
                    .height(Length::Fixed(GRID_CELL_HEIGHT)),
            );
        }
        grid = grid.push(line);
    }
    grid.into()
}

fn grid_cell<'a>(
    app: &'a FilesApp,
    index: usize,
    entry: &'a crate::ops::file_ops::FileEntry,
) -> Element<'a, Message> {
    let selected = app.selection.contains(&entry.path);
    let focused = app.focused.as_ref().is_some_and(|path| path == &entry.path);
    let cut = app.is_cut(&entry.path);
    let icon = icon_for(entry);
    let icon_color = if cut {
        theme::TEXT_DISABLED
    } else if entry.is_dir {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    };
    let name_color = if cut {
        theme::TEXT_DISABLED
    } else if entry.is_dir {
        theme::TEXT
    } else {
        theme::TEXT_SECONDARY
    };

    // Grid cells show only the icon and the name: no "Folder" label and no
    // file size. Both are centered horizontally and vertically inside the tile.
    let icon_box = container(icon_element(icon, GRID_NAME_ICON, icon_color))
        .width(Length::Fill)
        .height(Length::Fixed(GRID_NAME_ICON))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    let label_box = container(
        text(crate::ui::widgets::elide(&entry.name, grid_name_chars(app)))
            .size(12.0)
            .font(if entry.is_dir { FONT_BOLD } else { FONT })
            .color(name_color)
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .wrapping(iced::widget::text::Wrapping::None),
    )
    .width(Length::Fill)
    .height(Length::Fixed(15.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center);

    let card = button(
        column![icon_box, label_box]
            .spacing(0)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::FillPortion(1))
    .height(Length::Fixed(GRID_CELL_HEIGHT))
    .padding([1, 4])
    .on_press(Message::RowClicked(index))
    .style(theme::row(selected, focused, cut));

    mouse_area(card)
        .on_right_press(Message::RowRightClicked(index))
        .into()
}

fn icon_for(entry: &crate::ops::file_ops::FileEntry) -> &'static iced::widget::svg::Handle {
    if entry.is_dir {
        icons::folder_filled()
    } else if entry.mime.starts_with("image/") {
        icons::pictures()
    } else if entry.mime.starts_with("video/") {
        icons::videos()
    } else if entry.mime.starts_with("text/") {
        icons::file_text()
    } else {
        icons::file()
    }
}

fn centered_state<'a>(
    icon: &'static iced::widget::svg::Handle,
    title: &'a str,
    subtitle: &'a str,
    show_hint: bool,
) -> Element<'a, Message> {
    let mut content = column![
        container(icon_element(icon, 34.0, theme::TEXT_DISABLED))
            .padding(12)
            .style(|_| container::Style {
                background: Some(iced::Background::Color(theme::BG_HOVER)),
                border: theme::border(theme::BORDER_SOFT, 1.0, 8.0),
                ..Default::default()
            }),
        text(title)
            .size(13.5)
            .font(FONT_BOLD)
            .color(theme::TEXT_SECONDARY),
        text(subtitle)
            .size(11.0)
            .font(FONT)
            .color(theme::TEXT_MUTED)
            .width(Length::Fixed(340.0))
            .align_x(Alignment::Center),
    ]
    .spacing(9)
    .align_x(Alignment::Center);

    if show_hint {
        content = content.push(
            row![
                plain_icon_button(
                    icons::folder_plus(),
                    13.0,
                    Message::StartCreate(crate::app::CreateKind::Folder)
                ),
                plain_icon_button(icons::paste(), 13.0, Message::Paste),
                plain_icon_button(icons::terminal(), 13.0, Message::OpenTerminal(None)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        );
    }

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}
