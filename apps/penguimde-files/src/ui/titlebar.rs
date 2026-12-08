use crate::app::{FilesApp, Message, WindowControl};
use crate::ui::theme;
use crate::ui::widgets::icon_element;
use crate::ui::{FONT_BOLD, toolbar};
use iced::widget::{Space, container, mouse_area, row, stack, text};
use iced::window::Direction;
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, alignment, mouse};
use penguimde_ui::icons;

/// Single app-drawn header: window controls, drag area and every toolbar
/// action (navigation, breadcrumb, search, view toggles, create, terminal)
/// live on the same row. The compositor's own title bar is disabled so the
/// window never shows two stacked headers.
pub fn view(app: &FilesApp) -> Element<'_, Message> {
    let drag_area = mouse_area(
        container(
            row![
                icon_element(icons::folder(), 18.0, theme::ACCENT),
                text("Files").size(14.5).font(FONT_BOLD).color(theme::TEXT),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fixed(100.0))
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 10.0,
        }),
    )
    .on_press(Message::DragWindow)
    .on_double_click(Message::ToggleMaximize);

    let controls = row![
        traffic_light(
            icons::minimize(),
            Color::from_rgb(0.996, 0.737, 0.180),
            WindowControl::Minimize,
            app.window_focused,
            app.hovered_window_control == Some(WindowControl::Minimize),
            Message::MinimizeWindow,
        ),
        traffic_light(
            if app.maximized {
                icons::restore()
            } else {
                icons::maximize()
            },
            Color::from_rgb(0.157, 0.784, 0.251),
            WindowControl::Maximize,
            app.window_focused,
            app.hovered_window_control == Some(WindowControl::Maximize),
            Message::ToggleMaximize,
        ),
        traffic_light(
            icons::close(),
            Color::from_rgb(1.0, 0.373, 0.341),
            WindowControl::Close,
            app.window_focused,
            app.hovered_window_control == Some(WindowControl::Close),
            Message::CloseWindow,
        ),
    ]
    .spacing(0)
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 0.0,
    });

    let header = row![
        drag_area,
        vertical_divider(),
        container(toolbar::view(app))
            .width(Length::Fill)
            .height(Length::Fill),
        vertical_divider(),
        controls,
    ]
    .spacing(0)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fill);

    container(header)
        .width(Length::Fill)
        .height(Length::Fixed(theme::TITLEBAR_HEIGHT))
        .style(theme::titlebar())
        .into()
}

fn vertical_divider<'a>() -> Element<'a, Message> {
    container(
        Space::new()
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(22.0)),
    )
    .width(Length::Fixed(1.0))
    .height(Length::Fixed(22.0))
    .style(|_| container::Style {
        background: Some(Background::Color(theme::BORDER_SOFT)),
        ..Default::default()
    })
    .into()
}

fn traffic_light<'a>(
    handle: &'static iced::widget::svg::Handle,
    color: Color,
    kind: WindowControl,
    focused: bool,
    hovered: bool,
    message: Message,
) -> Element<'a, Message> {
    // Pila keeps the circles colored while the window is focused and fades
    // them to gray otherwise; hovering always restores the color and glyph.
    let fill = if focused || hovered {
        color
    } else {
        Color::from_rgb(0.33, 0.35, 0.39)
    };

    let glyph: Element<'a, Message> = if hovered {
        icon_element(handle, 9.5, Color::from_rgb(0.10, 0.10, 0.10))
    } else {
        Space::new().width(Length::Fixed(0.0)).into()
    };

    let dot = container(glyph)
        .width(Length::Fixed(13.0))
        .height(Length::Fixed(13.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

    // Pila's title bar gives each control a 26x28 logical-pixel cell with a
    // 13px circular button centered inside it. The whole cell is the hit area
    // (and the hover source), so the glyph reliably appears under the pointer.
    let cell = container(dot)
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(28.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    let hover_area = mouse_area(cell)
        .interaction(mouse::Interaction::Pointer)
        .on_press(message)
        .on_enter(Message::WindowControlHover(Some(kind)))
        .on_exit(Message::WindowControlHover(None));

    hover_area.into()
}

/// Invisible resize strips around the window. Client-side decorations mean the
/// compositor no longer provides its resize border, so the app has to expose
/// edges/corners that start a `xdg_toplevel.resize` grab.
pub fn resize_handles() -> Element<'static, Message> {
    const EDGE: f32 = 5.0;
    const CORNER: f32 = 12.0;

    let strip = |width: Length,
                 height: Length,
                 direction: Direction,
                 interaction: mouse::Interaction|
     -> Element<'static, Message> {
        mouse_area(Space::new().width(width).height(height))
            .interaction(interaction)
            .on_press(Message::ResizeWindow(direction))
            .into()
    };

    let layer = |content: Element<'static, Message>,
                 horizontal: alignment::Horizontal,
                 vertical: alignment::Vertical|
     -> Element<'static, Message> {
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(horizontal)
            .align_y(vertical)
            .into()
    };

    let mut handles = stack![];

    handles = handles.push(layer(
        strip(
            Length::Fill,
            Length::Fixed(EDGE),
            Direction::North,
            mouse::Interaction::ResizingVertically,
        ),
        alignment::Horizontal::Center,
        alignment::Vertical::Top,
    ));
    handles = handles.push(layer(
        strip(
            Length::Fill,
            Length::Fixed(EDGE),
            Direction::South,
            mouse::Interaction::ResizingVertically,
        ),
        alignment::Horizontal::Center,
        alignment::Vertical::Bottom,
    ));
    handles = handles.push(layer(
        strip(
            Length::Fixed(EDGE),
            Length::Fill,
            Direction::West,
            mouse::Interaction::ResizingHorizontally,
        ),
        alignment::Horizontal::Left,
        alignment::Vertical::Center,
    ));
    handles = handles.push(layer(
        strip(
            Length::Fixed(EDGE),
            Length::Fill,
            Direction::East,
            mouse::Interaction::ResizingHorizontally,
        ),
        alignment::Horizontal::Right,
        alignment::Vertical::Center,
    ));

    let corners = [
        (
            Direction::NorthWest,
            alignment::Horizontal::Left,
            alignment::Vertical::Top,
            mouse::Interaction::ResizingDiagonallyUp,
        ),
        (
            Direction::NorthEast,
            alignment::Horizontal::Right,
            alignment::Vertical::Top,
            mouse::Interaction::ResizingDiagonallyDown,
        ),
        (
            Direction::SouthWest,
            alignment::Horizontal::Left,
            alignment::Vertical::Bottom,
            mouse::Interaction::ResizingDiagonallyDown,
        ),
        (
            Direction::SouthEast,
            alignment::Horizontal::Right,
            alignment::Vertical::Bottom,
            mouse::Interaction::ResizingDiagonallyUp,
        ),
    ];

    for (direction, horizontal, vertical, interaction) in corners {
        handles = handles.push(layer(
            strip(
                Length::Fixed(CORNER),
                Length::Fixed(CORNER),
                direction,
                interaction,
            ),
            horizontal,
            vertical,
        ));
    }

    handles.into()
}
