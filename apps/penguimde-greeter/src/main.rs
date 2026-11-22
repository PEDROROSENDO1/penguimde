#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use chrono::Local;
use iced::widget::{Space, column, container, row, text, text_input};
use iced::{Alignment, Background, Border, Element, Length, Theme};
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::components::{accent_button, divider, pill_badge, popover_panel};
use penguimde_ui::fonts::{active_fonts, bold_font, ui_font};
use penguimde_ui::icons::{self, icon};
use penguimde_ui::theme::{
    MAC_BORDER_HAIRLINE, MAC_SURFACE_HOVER, MAC_TEXT_MUTED, MAC_TEXT_PRIMARY, MAC_TEXT_SECONDARY,
    styled_input, to_iced_theme, window_surface,
};

#[derive(Debug, Clone)]
enum Message {
    UsernameChanged(String),
    PasswordChanged(String),
    SubmitLogin,
}

struct GreeterApp {
    tokens: ThemeTokens,
    cached_theme: Theme,
    username: String,
    password: String,
    status: String,
}

impl GreeterApp {
    fn boot() -> Self {
        let tokens = ThemeTokens::load();
        let cached_theme = to_iced_theme(&tokens);
        let default_user = std::env::var("USER").unwrap_or_default();
        Self {
            tokens,
            cached_theme,
            username: default_user,
            password: String::new(),
            status: String::new(),
        }
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::UsernameChanged(u) => self.username = u,
            Message::PasswordChanged(p) => self.password = p,
            Message::SubmitLogin => {
                if self.username.trim().is_empty() {
                    self.status = "Informe seu nome de usuário.".to_string();
                } else {
                    self.status =
                        format!("Autenticando sessão rpila para '{}'...", self.username);
                    eprintln!(
                        "[penguimde-greeter] Login submit for user: {}",
                        self.username
                    );
                }
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let tokens = &self.tokens;
        let now = Local::now();
        let time_str = now.format("%H:%M").to_string();
        let date_str = now.format("%A, %d de %B").to_string();

        let clock_block = column![
            text(time_str)
                .size(56.0)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
            text(date_str)
                .size(15.0)
                .font(ui_font(tokens))
                .color(MAC_TEXT_MUTED),
        ]
        .spacing(4)
        .align_x(Alignment::Center);

        let avatar = container(icon(icons::penguin(), 32.0))
            .width(Length::Fixed(64.0))
            .height(Length::Fixed(64.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(MAC_SURFACE_HOVER)),
                border: Border {
                    color: MAC_BORDER_HAIRLINE,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            });

        let mut card_col = column![
            avatar,
            text("PenguinDE")
                .size(18.0)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
            pill_badge(tokens, "Sessão Wayland • rpila"),
            Space::new().height(4),
            text_input("Usuário", &self.username)
                .font(ui_font(tokens))
                .on_input(Message::UsernameChanged)
                .padding([9, 14])
                .style(move |_, status| styled_input(tokens, status)),
            text_input("Senha", &self.password)
                .font(ui_font(tokens))
                .secure(true)
                .on_input(Message::PasswordChanged)
                .on_submit(Message::SubmitLogin)
                .padding([9, 14])
                .style(move |_, status| styled_input(tokens, status)),
            row![
                Space::new().width(Length::Fill),
                accent_button(tokens, "Entrar na Sessão", Message::SubmitLogin),
                Space::new().width(Length::Fill),
            ],
        ]
        .spacing(12)
        .align_x(Alignment::Center)
        .width(Length::Fixed(330.0));

        if !self.status.is_empty() {
            card_col = card_col.push(divider());
            card_col = card_col.push(
                text(&self.status)
                    .size(12.0)
                    .font(ui_font(tokens))
                    .color(MAC_TEXT_SECONDARY),
            );
        }

        let card = popover_panel(tokens, card_col).padding(22);

        let layout = column![
            Space::new().height(Length::Fill),
            clock_block,
            Space::new().height(24),
            card,
            Space::new().height(Length::Fill),
        ]
        .align_x(Alignment::Center);

        container(layout)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| window_surface(tokens))
            .into()
    }

    fn theme(&self) -> Theme {
        self.cached_theme.clone()
    }
}

fn main() -> iced::Result {
    penguimde_ui::configure_vulkan_only();
    let initial_tokens = ThemeTokens::load();
    let mut app = iced::application(GreeterApp::boot, GreeterApp::update, GreeterApp::view)
        .title("PenguinDE Greeter")
        .theme(GreeterApp::theme)
        .default_font(ui_font(&initial_tokens));
    for &font in active_fonts(&initial_tokens) {
        app = app.font(font);
    }
    app.run()
}
