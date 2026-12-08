use crate::app::{ContextAction, FilesApp, Message};
use crate::ops::file_ops;
use crate::ui::FONT;
use crate::ui::theme;
use crate::ui::widgets::icon_element;
use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Element, Length, Padding, Vector};
use penguimde_ui::animation::lerp;
use penguimde_ui::{icons, motion_box};

pub fn view(app: &FilesApp) -> Option<Element<'_, Message>> {
    let menu_state = app.context_menu.as_ref()?;
    let target_mode = menu_state.target.is_some();
    let target_is_appimage = menu_state
        .target
        .as_deref()
        .is_some_and(file_ops::is_appimage);
    let appimage_needs_permission = menu_state
        .target
        .as_deref()
        .is_some_and(|path| file_ops::is_appimage(path) && !file_ops::is_executable(path));

    let mut items = column![].spacing(1).width(Length::Fill);

    if target_mode {
        items = items.push(item(
            icons::external_link(),
            "Open",
            Some("Enter"),
            ContextAction::Open,
            false,
        ));
        if target_is_appimage {
            let hint = if appimage_needs_permission {
                "dá permissão +x e executa"
            } else {
                "executa o AppImage"
            };
            items = items.push(item(
                icons::play(),
                "Executar",
                Some(hint),
                ContextAction::ExecuteAppImage,
                false,
            ));
        }
        items = items
            .push(item(
                icons::grid_apps(),
                "Open With…",
                None,
                ContextAction::OpenWith,
                false,
            ))
            .push(separator())
            .push(item(
                icons::cut(),
                "Cut",
                Some("Ctrl+X"),
                ContextAction::Cut,
                false,
            ))
            .push(item(
                icons::copy(),
                "Copy",
                Some("Ctrl+C"),
                ContextAction::Copy,
                false,
            ))
            .push(item(
                icons::paste(),
                "Paste",
                Some("Ctrl+V"),
                ContextAction::Paste,
                false,
            ))
            .push(separator())
            .push(item(
                icons::rename(),
                "Rename",
                Some("F2"),
                ContextAction::Rename,
                false,
            ))
            .push(item(
                icons::pin(),
                "Pin to sidebar",
                None,
                ContextAction::Pin,
                false,
            ))
            .push(item(
                icons::terminal(),
                "Open in Terminal",
                None,
                ContextAction::OpenTerminal,
                false,
            ))
            .push(separator())
            .push(item(
                icons::link(),
                "Copy Path",
                Some("Ctrl+Shift+C"),
                ContextAction::CopyPath,
                false,
            ))
            .push(item(
                icons::info(),
                "Properties",
                None,
                ContextAction::Properties,
                false,
            ))
            .push(separator())
            .push(item(
                icons::trash(),
                "Move to Trash",
                Some("Delete"),
                ContextAction::Trash,
                true,
            ))
            .push(item(
                icons::warning(),
                "Delete Permanently",
                Some("Shift+Del"),
                ContextAction::DeletePermanently,
                true,
            ));
    } else {
        items = items
            .push(item(
                icons::paste(),
                "Paste",
                Some("Ctrl+V"),
                ContextAction::Paste,
                false,
            ))
            .push(separator())
            .push(item(
                icons::folder_plus(),
                "New Folder",
                Some("Ctrl+Shift+N"),
                ContextAction::NewFolder,
                false,
            ))
            .push(item(
                icons::file_plus(),
                "New Empty File",
                None,
                ContextAction::NewFile,
                false,
            ))
            .push(separator())
            .push(item(
                icons::select_all(),
                "Select All",
                Some("Ctrl+A"),
                ContextAction::SelectAll,
                false,
            ))
            .push(item(
                icons::refresh(),
                "Refresh",
                Some("F5"),
                ContextAction::Refresh,
                false,
            ))
            .push(separator())
            .push(item(
                icons::terminal(),
                "Open in Terminal",
                None,
                ContextAction::OpenTerminal,
                false,
            ));
    }

    let p = app.overlay_anim.eased();
    let menu = motion_box(
        container(items)
            .width(Length::Fixed(252.0))
            .padding(4)
            .style(theme::popover()),
    )
    .scale(lerp(0.94, 1.0, p))
    .offset(Vector::new((1.0 - p) * -8.0, (1.0 - p) * -6.0))
    .anchor(0.0, 0.0);

    let x = menu_state.x.max(8.0);
    let y = menu_state.y.max(8.0);

    let positioned = container(
        column![
            Space::new().height(Length::Fixed(y)),
            row![Space::new().width(Length::Fixed(x)), menu],
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill);

    let backdrop = iced::widget::mouse_area(
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::CloseContext);

    Some(
        iced::widget::stack![backdrop, positioned]
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    )
}

fn item<'a>(
    icon: &'static iced::widget::svg::Handle,
    label: &'a str,
    shortcut: Option<&'a str>,
    action: ContextAction,
    danger: bool,
) -> Element<'a, Message> {
    let color = if danger {
        theme::DANGER
    } else {
        theme::TEXT_SECONDARY
    };
    let shortcut_element: Element<'a, Message> = if let Some(shortcut) = shortcut {
        text(shortcut)
            .size(9.5)
            .font(FONT)
            .color(theme::TEXT_DISABLED)
            .into()
    } else {
        Space::new().width(Length::Fixed(0.0)).into()
    };
    let content = row![
        icon_element(icon, 14.0, color),
        text(label)
            .size(12.5)
            .font(FONT)
            .color(if danger { theme::DANGER } else { theme::TEXT }),
        Space::new().width(Length::Fill),
        shortcut_element,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    button(content)
        .width(Length::Fill)
        .padding(Padding {
            top: 5.0,
            right: 7.0,
            bottom: 5.0,
            left: 7.0,
        })
        .on_press(Message::ContextAction(action))
        .style(theme::menu_item(danger))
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
