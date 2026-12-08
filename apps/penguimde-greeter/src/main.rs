#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod auth;

use auth::LoginError;
use chrono::Local;
use iced::widget::{Space, column, container, row, text, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length, Size, Task, Theme};
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::components::{accent_button, divider, pill_badge, popover_panel};
use penguimde_ui::fonts::{active_fonts, bold_font, ui_font};
use penguimde_ui::icons::{self, icon};
use penguimde_ui::theme::{
    MAC_BORDER_HAIRLINE, MAC_SURFACE_HOVER, MAC_TEXT_MUTED, MAC_TEXT_PRIMARY, MAC_TEXT_SECONDARY,
    styled_input, to_iced_theme, window_surface,
};

const ERROR_TEXT: Color = Color::from_rgb(0.949, 0.427, 0.427);

#[derive(Debug, Clone)]
enum Message {
    UsernameChanged(String),
    PasswordChanged(String),
    SubmitLogin,
    LoginFinished(Result<(), LoginError>),
}

struct GreeterApp {
    tokens: ThemeTokens,
    cached_theme: Theme,
    username: String,
    password: String,
    status: String,
    status_is_error: bool,
    authenticating: bool,
}

impl GreeterApp {
    fn boot() -> Self {
        let tokens = ThemeTokens::load();
        let cached_theme = to_iced_theme(&tokens);
        Self {
            tokens,
            cached_theme,
            username: auth::suggested_username(),
            password: String::new(),
            status: String::new(),
            status_is_error: false,
            authenticating: false,
        }
    }

    fn set_status(&mut self, message: impl Into<String>, is_error: bool) {
        self.status = message.into();
        self.status_is_error = is_error;
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::UsernameChanged(username) => {
                self.username = username;
                Task::none()
            }
            Message::PasswordChanged(password) => {
                self.password = password;
                Task::none()
            }
            Message::SubmitLogin => {
                if self.authenticating {
                    return Task::none();
                }
                let username = self.username.trim().to_string();
                if username.is_empty() {
                    self.set_status("Informe seu nome de usuário.", true);
                    return Task::none();
                }

                self.authenticating = true;
                self.set_status("Autenticando…", false);
                // The password leaves the widget state as soon as the request
                // starts; only the background task holds it until greetd has
                // finished the PAM exchange.
                let password = std::mem::take(&mut self.password);
                Task::perform(
                    async move { auth::login(username, password) },
                    Message::LoginFinished,
                )
            }
            Message::LoginFinished(Ok(())) => {
                // greetd starts the user session once this process exits.
                // Nothing else must keep the greeter's VT or DRM session alive.
                std::process::exit(0);
            }
            Message::LoginFinished(Err(error)) => {
                self.authenticating = false;
                self.password.clear();
                let message = if error.auth_failed {
                    error.message
                } else {
                    format!("Não foi possível entrar: {}", error.message)
                };
                self.set_status(message, true);
                Task::none()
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
                .on_submit(Message::SubmitLogin)
                .padding([9, 14])
                .width(Length::Fill)
                .style(move |_, status| styled_input(tokens, status)),
            text_input("Senha", &self.password)
                .font(ui_font(tokens))
                .secure(true)
                .on_input(Message::PasswordChanged)
                .on_submit(Message::SubmitLogin)
                .padding([9, 14])
                .width(Length::Fill)
                .style(move |_, status| styled_input(tokens, status)),
            row![
                Space::new().width(Length::Fill),
                accent_button(
                    tokens,
                    if self.authenticating {
                        "Autenticando…"
                    } else {
                        "Entrar na Sessão"
                    },
                    Message::SubmitLogin,
                ),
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
                    .color(if self.status_is_error {
                        ERROR_TEXT
                    } else {
                        MAC_TEXT_SECONDARY
                    })
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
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
        .window(iced::window::Settings {
            // The greeter is the only window on its VT: request fullscreen from
            // the compositor and never draw a title bar or resize border.
            size: Size::new(1920.0, 1080.0),
            fullscreen: true,
            decorations: false,
            resizable: false,
            minimizable: false,
            closeable: false,
            platform_specific: iced::window::settings::PlatformSpecific {
                // Must match the `app-id` in the greeter's rpila window rule.
                application_id: "penguimde-greeter".to_string(),
                ..Default::default()
            },
            ..Default::default()
        })
        .default_font(ui_font(&initial_tokens));
    for &font in active_fonts(&initial_tokens) {
        app = app.font(font);
    }
    app.run()
}
