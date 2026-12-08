use crate::app::{
    CREATE_INPUT, CreateKind, FilesApp, Message, Modal, OPEN_WITH_INPUT, RENAME_INPUT,
};
use crate::ops::file_ops::{ConflictPolicy, FileDetails};
use crate::ui::theme;
use crate::ui::widgets::{icon_element, text_button};
use crate::ui::{FONT, FONT_BOLD};
use iced::widget::{Space, button, column, container, mouse_area, row, text, text_input};
use iced::{Alignment, Element, Length, Padding, Vector};
use penguimde_ui::animation::lerp;
use penguimde_ui::{icons, motion_box};
use std::path::Path;

pub fn view(app: &FilesApp) -> Option<Element<'_, Message>> {
    let modal = app.modal.as_ref()?;
    let card = match modal {
        Modal::Rename {
            path,
            is_dir,
            stem,
            extension,
            error,
        } => rename(path, *is_dir, stem, extension.as_deref(), error.as_deref()),
        Modal::Create { kind, value, error } => create(*kind, value, error.as_deref()),
        Modal::Delete { paths, .. } => delete(paths),
        Modal::Conflicts {
            destination,
            conflicts,
            ..
        } => conflicts_modal(destination, conflicts),
        Modal::Properties { path, details } => properties(path, details.as_ref()),
        Modal::OpenWith { path, value, error } => open_with(path, value, error.as_deref()),
    };

    let p = app.overlay_anim.eased();
    let protected: Element<'_, Message> = motion_box(mouse_area(card).on_press(Message::Noop))
        .scale(lerp(0.965, 1.0, p))
        .offset(Vector::new(0.0, (1.0 - p) * 12.0))
        .anchor(0.5, 0.5)
        .into();

    Some(
        mouse_area(
            container(protected)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .padding(24)
                .style(theme::backdrop_with_alpha(p)),
        )
        .on_press(Message::CancelModal)
        .into(),
    )
}

fn frame<'a>(
    icon: &'static iced::widget::svg::Handle,
    accent: iced::Color,
    title: &'a str,
    subtitle: &'a str,
    body: Element<'a, Message>,
    footer: Element<'a, Message>,
    width: f32,
) -> Element<'a, Message> {
    let header = row![
        container(icon_element(icon, 18.0, accent))
            .padding(8)
            .style(move |_| container::Style {
                background: Some(iced::Background::Color(iced::Color { a: 0.12, ..accent })),
                border: theme::border(accent, 1.0, 6.0),
                ..Default::default()
            }),
        column![
            text(title).size(14.0).font(FONT_BOLD).color(theme::TEXT),
            text(subtitle)
                .size(11.5)
                .font(FONT)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    container(
        column![
            header,
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(|_| {
                container::Style {
                    background: Some(iced::Background::Color(theme::BORDER_SOFT)),
                    ..Default::default()
                }
            }),
            body,
            footer,
        ]
        .spacing(13)
        .width(Length::Fill),
    )
    .width(Length::Fixed(width))
    .padding(16)
    .style(theme::modal())
    .into()
}

fn footer<'a>(cancel: bool, primary: Element<'a, Message>) -> Element<'a, Message> {
    let mut row = row![Space::new().width(Length::Fill)].spacing(7);
    if cancel {
        row = row.push(text_button("Cancel", Message::CancelModal, false));
    }
    row = row.push(primary);
    row.align_y(Alignment::Center).into()
}

fn rename<'a>(
    path: &'a Path,
    is_dir: bool,
    stem: &'a str,
    extension: Option<&'a str>,
    error: Option<&'a str>,
) -> Element<'a, Message> {
    let extension_element: Element<'_, Message> = if let Some(extension) = extension {
        container(
            text(format!(".{extension}"))
                .size(11.0)
                .font(FONT_BOLD)
                .color(theme::TEXT_MUTED),
        )
        .padding([7, 8])
        .style(|_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(theme::BG_ACTIVE)),
            border: theme::border(theme::BORDER, 1.0, 5.0),
            ..Default::default()
        })
        .into()
    } else {
        Space::new().width(Length::Fixed(0.0)).into()
    };

    let input = row![
        text_input("Name", stem)
            .id(RENAME_INPUT)
            .on_input(Message::RenameChanged)
            .on_submit(Message::SubmitRename)
            .padding([7, 10])
            .size(13)
            .font(FONT)
            .style(theme::text_input_style)
            .width(Length::Fill),
        extension_element,
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let extension_hint: Element<'_, Message> = if extension.is_some() {
        text("Only the name stem is edited here; the extension is preserved.")
            .size(9.5)
            .font(FONT)
            .color(theme::TEXT_MUTED)
            .into()
    } else {
        Space::new().height(Length::Fixed(0.0)).into()
    };

    let body = column![
        label("Location"),
        value_text(
            path.parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        ),
        Space::new().height(Length::Fixed(2.0)),
        label(if is_dir { "Folder name" } else { "File name" }),
        input,
        extension_hint,
        error_line(error),
    ]
    .spacing(5)
    .width(Length::Fill);

    frame(
        icons::rename(),
        theme::ACCENT,
        "Rename",
        "Choose a new name for this item",
        body.into(),
        footer(true, primary("Rename", Message::SubmitRename)),
        430.0,
    )
}

fn create<'a>(kind: CreateKind, value: &'a str, error: Option<&'a str>) -> Element<'a, Message> {
    let (title, subtitle, icon) = match kind {
        CreateKind::Folder => (
            "New Folder",
            "Create an empty folder in this location",
            icons::folder_plus(),
        ),
        CreateKind::File => (
            "New Empty File",
            "Create a zero-byte file in this location",
            icons::file_plus(),
        ),
    };
    let body = column![
        label("Name"),
        text_input("untitled", value)
            .id(CREATE_INPUT)
            .on_input(Message::CreateChanged)
            .on_submit(Message::SubmitCreate)
            .padding([7, 10])
            .size(13)
            .font(FONT)
            .style(theme::text_input_style),
        error_line(error),
    ]
    .spacing(5)
    .width(Length::Fill);

    frame(
        icon,
        theme::ACCENT,
        title,
        subtitle,
        body.into(),
        footer(true, primary("Create", Message::SubmitCreate)),
        400.0,
    )
}

fn delete<'a>(paths: &'a [std::path::PathBuf]) -> Element<'a, Message> {
    let mut names = column![].spacing(3);
    for path in paths.iter().take(6) {
        names = names.push(
            row![
                icon_element(icons::file(), 11.0, theme::TEXT_MUTED),
                text(
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                )
                .size(10.5)
                .font(FONT)
                .color(theme::TEXT_SECONDARY)
                .wrapping(iced::widget::text::Wrapping::None),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }
    if paths.len() > 6 {
        names = names.push(
            text(format!("and {} more…", paths.len() - 6))
                .size(10.0)
                .font(FONT)
                .color(theme::TEXT_MUTED),
        );
    }

    let body = column![
        container(
            row![
                icon_element(icons::warning(), 16.0, theme::DANGER),
                text(format!(
                    "{} item(s) will be permanently removed. This cannot be undone.",
                    paths.len()
                ))
                .size(11.0)
                .font(FONT)
                .color(theme::TEXT_SECONDARY),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(10)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(iced::Color {
                a: 0.10,
                ..theme::DANGER
            })),
            border: theme::border(theme::DANGER, 1.0, 6.0),
            ..Default::default()
        }),
        names,
    ]
    .spacing(8)
    .width(Length::Fill);

    frame(
        icons::warning(),
        theme::DANGER,
        "Delete permanently?",
        "This action bypasses the Trash",
        body.into(),
        footer(
            true,
            danger("Delete Permanently", Message::ConfirmPermanentDelete),
        ),
        450.0,
    )
}

fn conflicts_modal<'a>(
    destination: &'a Path,
    items: &'a [std::path::PathBuf],
) -> Element<'a, Message> {
    let mut names = column![].spacing(3);
    for path in items.iter().take(5) {
        names = names.push(
            text(
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            )
            .size(10.5)
            .font(FONT)
            .color(theme::TEXT_SECONDARY),
        );
    }
    if items.len() > 5 {
        names = names.push(
            text(format!("and {} more…", items.len() - 5))
                .size(10.0)
                .font(FONT)
                .color(theme::TEXT_MUTED),
        );
    }

    let body = column![
        text("The destination already contains items with these names:")
            .size(11.0)
            .font(FONT)
            .color(theme::TEXT_SECONDARY),
        container(names)
            .padding(9)
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(iced::Background::Color(theme::BG_INPUT)),
                border: theme::border(theme::BORDER_SOFT, 1.0, 5.0),
                ..Default::default()
            }),
        text(format!("Destination: {}", destination.display()))
            .size(9.5)
            .font(FONT)
            .color(theme::TEXT_MUTED)
            .wrapping(iced::widget::text::Wrapping::Word),
        text("Apply the same policy to every conflict:")
            .size(10.5)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED),
    ]
    .spacing(7)
    .width(Length::Fill);

    let actions = row![
        Space::new().width(Length::Fill),
        text_button("Cancel", Message::CancelModal, false),
        text_button("Skip all", Message::PasteWith(ConflictPolicy::Skip), false),
        text_button(
            "Auto-rename",
            Message::PasteWith(ConflictPolicy::AutoRename),
            false
        ),
        text_button(
            "Overwrite all",
            Message::PasteWith(ConflictPolicy::Overwrite),
            true
        ),
    ]
    .spacing(7)
    .align_y(Alignment::Center);

    frame(
        icons::warning(),
        theme::WARNING,
        "Resolve conflicts",
        "Some items already exist at this location",
        body.into(),
        actions.into(),
        560.0,
    )
}

fn properties<'a>(
    path: &'a Path,
    details: Option<&'a Result<FileDetails, String>>,
) -> Element<'a, Message> {
    let body: Element<'a, Message> = match details {
        None => container(
            row![
                icon_element(icons::refresh(), 13.0, theme::TEXT_MUTED),
                text("Reading metadata…")
                    .size(11.0)
                    .font(FONT)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding(8)
        .into(),
        Some(Err(error)) => text(error.clone())
            .size(11.0)
            .font(FONT)
            .color(theme::DANGER)
            .into(),
        Some(Ok(details)) => properties_body(details),
    };

    let title = details
        .and_then(|result| result.as_ref().ok())
        .map(|details| details.name.as_str())
        .unwrap_or_else(|| {
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Properties")
        });

    frame(
        icons::info(),
        theme::ACCENT,
        title,
        "File properties",
        body,
        footer(false, text_button("Close", Message::CancelModal, true)),
        560.0,
    )
}

fn properties_body<'a>(details: &'a FileDetails) -> Element<'a, Message> {
    let permissions = format!("{}  ({:o})", details.permissions, details.mode & 0o7777);
    let size = format!(
        "{}  ({} bytes){}",
        details.size_label,
        details.exact_size,
        details
            .item_count
            .map(|count| format!("  ·  {count} items"))
            .unwrap_or_default()
    );

    let mut rows = column![].spacing(5).width(Length::Fill);
    rows = rows
        .push(prop_row("Path", details.path.display().to_string(), true))
        .push(prop_row("Type", details.kind_label.clone(), false))
        .push(prop_row("MIME type", details.mime.clone(), true))
        .push(prop_row("Size", size, false))
        .push(prop_row("Permissions", permissions, true))
        .push(prop_row(
            "Owner",
            format!("{} : {}", details.owner, details.group),
            false,
        ))
        .push(prop_row("Modified", details.modified.clone(), false))
        .push(prop_row("Created", details.created.clone(), false))
        .push(prop_row("Accessed", details.accessed.clone(), false));

    if details.is_symlink {
        rows = rows.push(prop_row(
            "Link target",
            details
                .symlink_target
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "—".to_string()),
            true,
        ));
    }
    if details.readonly {
        rows = rows.push(prop_row("Read only", "Yes".to_string(), false));
    }

    rows.into()
}

fn prop_row<'a>(label: &'a str, value: String, mono: bool) -> Element<'a, Message> {
    row![
        text(label)
            .size(10.0)
            .font(FONT_BOLD)
            .color(theme::TEXT_MUTED)
            .width(Length::Fixed(94.0)),
        text(value)
            .size(10.5)
            .font(if mono { FONT_BOLD } else { FONT })
            .color(theme::TEXT_SECONDARY)
            .width(Length::Fill)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
    ]
    .spacing(8)
    .align_y(Alignment::Start)
    .width(Length::Fill)
    .into()
}

fn open_with<'a>(path: &'a Path, command: &'a str, error: Option<&'a str>) -> Element<'a, Message> {
    let body = column![
        label("Open"),
        value_text(path.display().to_string()),
        Space::new().height(Length::Fixed(2.0)),
        label("Application or command"),
        text_input("e.g. gimp, mpv, code", command)
            .id(OPEN_WITH_INPUT)
            .on_input(Message::OpenWithChanged)
            .on_submit(Message::SubmitOpenWith)
            .padding([7, 10])
            .size(13)
            .font(FONT)
            .style(theme::text_input_style),
        text("The selected file path is passed as the first argument.")
            .size(9.5)
            .font(FONT)
            .color(theme::TEXT_MUTED),
        error_line(error),
    ]
    .spacing(5)
    .width(Length::Fill);

    frame(
        icons::external_link(),
        theme::ACCENT,
        "Open With",
        "Launch a specific application",
        body.into(),
        footer(true, primary("Open", Message::SubmitOpenWith)),
        430.0,
    )
}

fn label<'a>(value: &'a str) -> Element<'a, Message> {
    text(value)
        .size(10.5)
        .font(FONT_BOLD)
        .color(theme::TEXT_MUTED)
        .into()
}

fn value_text<'a>(value: String) -> Element<'a, Message> {
    text(value)
        .size(11.5)
        .font(FONT)
        .color(theme::TEXT_SECONDARY)
        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
        .into()
}

fn error_line<'a>(error: Option<&'a str>) -> Element<'a, Message> {
    if let Some(error) = error {
        text(error)
            .size(11.0)
            .font(FONT)
            .color(theme::DANGER)
            .into()
    } else {
        Space::new().height(Length::Fixed(0.0)).into()
    }
}

fn primary<'a>(label: &'a str, message: Message) -> Element<'a, Message> {
    button(
        text(label)
            .size(12.5)
            .font(FONT_BOLD)
            .color(theme::ACCENT_TEXT),
    )
    .padding(Padding {
        top: 7.0,
        right: 13.0,
        bottom: 7.0,
        left: 13.0,
    })
    .on_press(message)
    .style(theme::accent_button)
    .into()
}

fn danger<'a>(label: &'a str, message: Message) -> Element<'a, Message> {
    button(
        text(label)
            .size(12.5)
            .font(FONT_BOLD)
            .color(theme::ACCENT_TEXT),
    )
    .padding(Padding {
        top: 7.0,
        right: 13.0,
        bottom: 7.0,
        left: 13.0,
    })
    .on_press(message)
    .style(theme::danger_button)
    .into()
}
