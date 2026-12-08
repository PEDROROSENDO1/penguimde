use crate::ui::theme;
use iced::widget::{Space, button, container, svg, text, tooltip};
use iced::{Background, Border, Color, Element, Length};

pub fn elide(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_string();
    }
    let mut out: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn icon_element<'a, Message: 'a>(
    handle: &'static svg::Handle,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    svg(handle.clone())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
}

pub fn icon_button<'a, Message: Clone + 'a>(
    handle: &'static svg::Handle,
    size: f32,
    active: bool,
    message: Message,
    tip: &'a str,
) -> Element<'a, Message> {
    let color = if active {
        theme::ACCENT
    } else {
        theme::TEXT_SECONDARY
    };
    let control = button(icon_element(handle, size, color))
        .padding([5, 7])
        .on_press(message)
        .style(theme::icon_button(active));

    tooltip(
        control,
        tip_container(text(tip).size(11).color(theme::TEXT)),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .into()
}

pub fn icon_button_disabled<'a, Message: Clone + 'a>(
    handle: &'static svg::Handle,
    size: f32,
    tip: &'a str,
) -> Element<'a, Message> {
    tooltip(
        button(icon_element(handle, size, theme::TEXT_DISABLED))
            .padding([5, 7])
            .style(theme::icon_button(false)),
        tip_container(text(tip).size(11).color(theme::TEXT)),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .into()
}

pub fn plain_icon_button<'a, Message: Clone + 'a>(
    handle: &'static svg::Handle,
    size: f32,
    message: Message,
) -> Element<'a, Message> {
    button(icon_element(handle, size, theme::TEXT_MUTED))
        .padding([4, 5])
        .on_press(message)
        .style(theme::icon_button(false))
        .into()
}

pub fn text_button<'a, Message: Clone + 'a>(
    label: impl text::IntoFragment<'a>,
    message: Message,
    accent: bool,
) -> Element<'a, Message> {
    let style = if accent {
        theme::accent_button as fn(&iced::Theme, button::Status) -> button::Style
    } else {
        theme::secondary_button as fn(&iced::Theme, button::Status) -> button::Style
    };
    button(text(label).size(11.5).font(crate::ui::FONT_BOLD))
        .padding([5, 10])
        .on_press(message)
        .style(style)
        .into()
}

pub fn tip_container<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
) -> container::Container<'a, Message> {
    container(content)
        .padding([4, 7])
        .style(|_| container::Style {
            background: Some(Background::Color(theme::BG_ACTIVE)),
            border: Border {
                color: theme::BORDER,
                width: 1.0,
                radius: 4.0.into(),
            },
            text_color: Some(theme::TEXT),
            ..Default::default()
        })
}

pub fn section_label<'a, Message: 'a>(label: &'a str) -> Element<'a, Message> {
    container(
        text(label.to_uppercase())
            .size(10.5)
            .font(crate::ui::FONT_BOLD)
            .color(theme::TEXT_MUTED),
    )
    .padding(iced::Padding {
        top: 10.0,
        right: 12.0,
        bottom: 4.0,
        left: 12.0,
    })
    .width(Length::Fill)
    .into()
}

pub fn hairline<'a, Message: 'a>() -> Element<'a, Message> {
    container(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|_| container::Style {
            background: Some(Background::Color(theme::BORDER_SOFT)),
            ..Default::default()
        })
        .into()
}
