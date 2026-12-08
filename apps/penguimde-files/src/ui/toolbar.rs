use crate::app::{FilesApp, Message, PATH_INPUT, SEARCH_INPUT};
use crate::ui::theme;
use crate::ui::widgets::{hairline, icon_button, icon_button_disabled, icon_element, text_button};
use crate::ui::{FONT, FONT_BOLD};
use iced::widget::{Space, button, container, row, text, text_input};
use iced::{Alignment, Element, Length, Padding};
use penguimde_ui::icons;

pub fn view(app: &FilesApp) -> Element<'_, Message> {
    let history = row![
        if app.can_go_back() {
            icon_button(
                icons::arrow_left(),
                16.0,
                false,
                Message::Back,
                "Back  (Alt+←)",
            )
        } else {
            icon_button_disabled(icons::arrow_left(), 16.0, "Back")
        },
        if app.can_go_forward() {
            icon_button(
                icons::arrow_right(),
                16.0,
                false,
                Message::Forward,
                "Forward  (Alt+→)",
            )
        } else {
            icon_button_disabled(icons::arrow_right(), 16.0, "Forward")
        },
        icon_button(icons::arrow_up(), 16.0, false, Message::Up, "Parent folder"),
    ]
    .spacing(1)
    .align_y(Alignment::Center);

    // The path area doubles as the search field: clicking the magnifier replaces
    // the breadcrumb with an input, and closing it restores the path.
    let path_area = if app.search_editing {
        let field = text_input("Search this folder…", &app.filter)
            .id(SEARCH_INPUT)
            .on_input(Message::FilterChanged)
            .on_submit(Message::OpenFocused)
            .padding([6, 10])
            .size(13.0)
            .font(FONT)
            .style(theme::text_input_style)
            .width(Length::Fill);
        row![
            icon_element(icons::search(), 13.0, theme::ACCENT),
            field,
            if app.filter.is_empty() {
                Space::new().width(Length::Fixed(0.0)).into()
            } else {
                crate::ui::widgets::plain_icon_button(icons::close(), 12.0, Message::ClearFilter)
            },
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    } else if app.path_editing {
        let field = text_input("/path/to/folder", &app.path_input)
            .id(PATH_INPUT)
            .on_input(Message::PathInputChanged)
            .on_submit(Message::SubmitPath)
            .padding([6, 10])
            .size(13.0)
            .font(FONT)
            .style(theme::text_input_style)
            .width(Length::Fill);
        row![
            icon_element(icons::terminal(), 13.0, theme::TEXT_MUTED),
            field,
            icon_button(
                icons::check(),
                14.0,
                false,
                Message::SubmitPath,
                "Go to path  (Enter)"
            ),
            icon_button(
                icons::close(),
                14.0,
                false,
                Message::PathEditing(false),
                "Cancel  (Esc)"
            ),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    } else {
        breadcrumb_row(app)
    };

    let search_toggle = if app.search_editing {
        icon_button(
            icons::close(),
            15.0,
            true,
            Message::SearchEditing(false),
            "Close search  (Esc)",
        )
    } else {
        icon_button(
            icons::search(),
            15.0,
            false,
            Message::StartSearch,
            "Search  (Ctrl+F)",
        )
    };

    let menu = icon_button(
        icons::menu(),
        16.0,
        app.header_menu,
        Message::ToggleHeaderMenu,
        "View & display options",
    );

    // A selected AppImage gets a one-click action that grants the executable
    // bit and launches the bundle, so the permission fix is discoverable.
    let execute_action: Option<Element<'_, Message>> = {
        let selected = app.selected_paths();
        if selected.len() == 1 && crate::ops::file_ops::is_appimage(&selected[0]) {
            Some(text_button(
                "▶  Executar",
                Message::ExecuteAppImage(selected[0].clone()),
                true,
            ))
        } else {
            None
        }
    };

    let mut bar = row![
        history,
        hairline_vertical(),
        search_toggle,
        container(path_area)
            .width(Length::Fill)
            .height(Length::Fixed(34.0))
            .align_y(Alignment::Center),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if let Some(execute_action) = execute_action {
        bar = bar.push(execute_action);
    }
    bar.push(hairline_vertical())
        .push(menu)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: 6.0,
            right: 8.0,
            bottom: 6.0,
            left: 2.0,
        })
        .into()
}

fn breadcrumb_row<'a>(app: &'a FilesApp) -> Element<'a, Message> {
    let segments = breadcrumb_segments(&app.cwd);
    let mut crumbs = row![].spacing(2).align_y(Alignment::Center);

    let hidden = segments.len().saturating_sub(4);
    if hidden > 0 {
        crumbs = crumbs.push(
            button(text("…").size(12.5).font(FONT).color(theme::TEXT_MUTED))
                .padding([4, 7])
                .on_press(Message::Navigate(std::path::PathBuf::from("/")))
                .style(theme::breadcrumb_segment(false)),
        );
        crumbs = crumbs.push(chevron());
    }

    let start = hidden;
    for (index, (label, path)) in segments.iter().enumerate().skip(start) {
        if index > start {
            crumbs = crumbs.push(chevron());
        }
        let is_last = index + 1 == segments.len();
        crumbs = crumbs.push(
            button(
                text(label.clone())
                    .size(12.5)
                    .font(if is_last { FONT_BOLD } else { FONT })
                    .color(if is_last {
                        theme::TEXT
                    } else {
                        theme::TEXT_SECONDARY
                    }),
            )
            .padding([4, 7])
            .on_press(Message::Navigate(path.clone()))
            .style(theme::breadcrumb_segment(is_last)),
        );
    }

    crumbs = crumbs.push(Space::new().width(Length::Fixed(2.0)));
    crumbs = crumbs.push(crate::ui::widgets::plain_icon_button(
        icons::rename(),
        13.0,
        Message::PathEditing(true),
    ));

    iced::widget::mouse_area(
        container(crumbs)
            .width(Length::Fill)
            .height(Length::Fixed(34.0))
            .align_y(Alignment::Center)
            .padding([0, 8])
            .style(|_| container::Style {
                background: Some(iced::Background::Color(theme::BG_INPUT)),
                border: theme::border(theme::BORDER_SOFT, 1.0, 5.0),
                ..Default::default()
            }),
    )
    .on_press(Message::PathEditing(true))
    .into()
}

fn breadcrumb_segments(path: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    let mut segments = vec![("/".to_string(), std::path::PathBuf::from("/"))];
    let mut current = std::path::PathBuf::from("/");
    for component in path.components() {
        use std::path::Component;
        if let Component::Normal(name) = component {
            current.push(name);
            segments.push((
                crate::ui::widgets::elide(&name.to_string_lossy(), 22),
                current.clone(),
            ));
        }
    }
    if segments.len() == 1 && path != std::path::Path::new("/") {
        segments.push((path.display().to_string(), path.to_path_buf()));
    }
    segments
}

fn chevron<'a>() -> Element<'a, Message> {
    icon_element(icons::chevron_right(), 12.0, theme::TEXT_MUTED)
}

fn hairline_vertical<'a>() -> Element<'a, Message> {
    container(
        Space::new()
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(22.0)),
    )
    .width(Length::Fixed(1.0))
    .height(Length::Fixed(22.0))
    .style(|_| container::Style {
        background: Some(iced::Background::Color(theme::BORDER)),
        ..Default::default()
    })
    .into()
}

// Keep `text_button` and `hairline` available for future toolbar actions.
#[allow(dead_code)]
fn _unused<'a>(_app: &'a FilesApp) -> Element<'a, Message> {
    iced::widget::column![hairline(), text_button("", Message::Noop, false),].into()
}
