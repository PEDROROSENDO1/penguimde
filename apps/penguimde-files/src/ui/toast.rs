use crate::app::{FilesApp, Message, TOAST_LIFETIME};
use crate::ui::theme::{self, ToastKind};
use crate::ui::widgets::{icon_element, plain_icon_button};
use crate::ui::{FONT, FONT_BOLD};
use iced::widget::{Space, container, row, text};
use iced::{Alignment, Element, Length, Padding, Vector};
use penguimde_ui::animation::lerp;
use penguimde_ui::icons;
use penguimde_ui::motion_box;

pub fn view(app: &FilesApp) -> Option<Element<'_, Message>> {
    let toast = app.toast.as_ref()?;
    let p = toast.anim.eased();
    if p <= 0.001 {
        return None;
    }

    let (icon, label) = match toast.kind {
        ToastKind::Info => (icons::info(), "Informação"),
        ToastKind::Success => (icons::check(), "Concluído"),
        ToastKind::Warning => (icons::warning(), "Aviso"),
        ToastKind::Error => (icons::warning(), "Erro"),
    };
    let accent = toast.kind.accent();
    let opacity = p.clamp(0.0, 1.0);

    let icon_tile = container(icon_element(icon, 16.0, theme::fade(accent, opacity)))
        .width(Length::Fixed(34.0))
        .height(Length::Fixed(34.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(theme::fade(accent, 0.16 * opacity))),
            border: theme::border(theme::fade(accent, 0.55 * opacity), 1.0, 9.0),
            ..Default::default()
        });

    let body = iced::widget::column![
        text(label)
            .size(9.5)
            .font(FONT_BOLD)
            .color(theme::fade(accent, opacity)),
        text(toast.message.as_str())
            .size(12.5)
            .font(FONT)
            .color(theme::fade(theme::TEXT, opacity))
            .width(Length::Fixed(286.0))
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
    ]
    .spacing(3);

    let content = row![
        icon_tile,
        body,
        Space::new().width(Length::Fill),
        plain_icon_button(icons::close(), 11.0, Message::DismissToast),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    // Thin lifetime bar: drains smoothly as the notification approaches
    // auto-dismiss, so the timeout is visible instead of a surprise.
    let remaining = (1.0 - toast.created.elapsed().as_secs_f32() / TOAST_LIFETIME.as_secs_f32())
        .clamp(0.0, 1.0);
    let filled = (remaining * 1000.0).round() as u16;
    let empty = 1000u16.saturating_sub(filled);

    let mut bar = row![].spacing(0).width(Length::Fill);
    if filled > 0 {
        bar = bar.push(
            container(Space::new().width(Length::Fill).height(Length::Fixed(2.0)))
                .width(Length::FillPortion(filled))
                .height(Length::Fixed(2.0))
                .style(move |_| container::Style {
                    background: Some(iced::Background::Color(theme::fade(accent, 0.85 * opacity))),
                    border: theme::border(iced::Color::TRANSPARENT, 0.0, 999.0),
                    ..Default::default()
                }),
        );
    }
    if empty > 0 {
        bar = bar.push(
            container(Space::new().width(Length::Fill).height(Length::Fixed(2.0)))
                .width(Length::FillPortion(empty))
                .height(Length::Fixed(2.0))
                .style(move |_| container::Style {
                    background: Some(iced::Background::Color(theme::fade(
                        theme::BG_ACTIVE,
                        0.8 * opacity,
                    ))),
                    border: theme::border(iced::Color::TRANSPARENT, 0.0, 999.0),
                    ..Default::default()
                }),
        );
    }

    let card = container(
        iced::widget::column![content, bar]
            .spacing(10)
            .width(Length::Fill),
    )
    .width(Length::Fixed(384.0))
    .padding(Padding {
        top: 12.0,
        right: 12.0,
        bottom: 11.0,
        left: 12.0,
    })
    .style(theme::toast_card(toast.kind, opacity));

    // Slide up from the bottom-right while scaling into place. Anchoring the
    // transform at the bottom-right corner keeps the shadow and margin stable.
    let animated = motion_box(card)
        .scale(lerp(0.94, 1.0, p))
        .offset(Vector::new((1.0 - p) * 28.0, (1.0 - p) * 16.0))
        .anchor(1.0, 1.0);

    Some(
        container(animated)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 18.0,
                bottom: theme::STATUS_HEIGHT + 18.0,
                left: 0.0,
            })
            .into(),
    )
}
