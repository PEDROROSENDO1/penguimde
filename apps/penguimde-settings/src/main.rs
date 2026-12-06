#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use iced::font::Weight;
use iced::widget::{Space, button, column, container, row, scrollable, slider, text};
use iced::{Alignment, Background, Border, Element, Length, Theme};
use penguimde_core::config::PenguinConfig;
use penguimde_core::ipc::{IpcCommand, send_command};
use penguimde_core::theme::{FontPreset, ThemeTokens};
use penguimde_ui::components::{
    accent_button, confirm_modal, divider, glass_card, pill_badge, secondary_button,
    section_header, sidebar_nav_button, sidebar_panel,
};
use penguimde_ui::fonts::{BUNDLED_FONTS, bold_font, font_for, ui_font};
use penguimde_ui::icons::{self, icon};
use penguimde_ui::theme::{
    MAC_BLUE_NORMAL, MAC_BORDER_HAIRLINE, MAC_BORDER_HOVER, MAC_SURFACE_CARD, MAC_SURFACE_HOVER,
    MAC_TEXT_MUTED, MAC_TEXT_PRIMARY, MAC_TEXT_SECONDARY, rgba, styled_slider, to_iced_theme,
    window_surface,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Appearance,
    TopBarAndDock,
    About,
}

#[derive(Debug, Clone)]
enum Message {
    SelectTab(Tab),
    ApplyPreset(ThemeTokens),
    SetFont(FontPreset),
    SetPanelRadius(f32),
    SetCardRadius(f32),
    SetTopBarHeight(u32),
    ToggleClockSeconds,
    SetDockIconSize(u32),
    SaveAndApply,
    RequestResetConfirm,
    CancelResetConfirm,
    ConfirmResetDefaults,
}

struct SettingsApp {
    tab: Tab,
    tokens: ThemeTokens,
    config: PenguinConfig,
    cached_theme: Theme,
    status: String,
    confirm_reset: bool,
}

impl SettingsApp {
    fn boot() -> Self {
        let tokens = ThemeTokens::load();
        let config = PenguinConfig::load();
        let cached_theme = to_iced_theme(&tokens);
        Self {
            tab: Tab::Appearance,
            tokens,
            config,
            cached_theme,
            status: "Pronto. Todas as alterações aplicam ao vivo no Shell.".to_string(),
            confirm_reset: false,
        }
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::SelectTab(t) => self.tab = t,
            Message::ApplyPreset(preset) => {
                let current_font = self.tokens.typography.font;
                self.tokens = preset;
                self.tokens.typography.font = current_font;
                self.cached_theme = to_iced_theme(&self.tokens);
                self.status = format!("Perfil '{}' selecionado.", self.tokens.name);
            }
            Message::SetFont(font) => {
                self.tokens.typography.font = font;
                match self.tokens.save() {
                    Ok(()) => {
                        let _ = send_command(&IpcCommand::ReloadConfig);
                        self.status = format!(
                            "Fonte '{}' aplicada ao vivo no Settings e no Shell.",
                            font.label()
                        );
                    }
                    Err(e) => {
                        self.status = format!("Erro ao salvar fonte: {e}");
                    }
                }
            }
            Message::SetPanelRadius(r) => {
                self.tokens.radii.panel = r;
            }
            Message::SetCardRadius(r) => {
                self.tokens.radii.card = r;
            }
            Message::SetTopBarHeight(h) => {
                self.config.top_bar.height = h.clamp(28, 32);
            }
            Message::ToggleClockSeconds => {
                self.config.top_bar.show_clock_seconds = !self.config.top_bar.show_clock_seconds;
            }
            Message::SetDockIconSize(sz) => {
                self.config.dock.icon_size = sz;
            }
            Message::SaveAndApply => {
                let res1 = self.tokens.save();
                let res2 = self.config.save();
                match (res1, res2) {
                    (Ok(()), Ok(())) => {
                        let _ = send_command(&IpcCommand::ReloadConfig);
                        self.status =
                            "Salvo e sincronizado ao vivo com o PenguinDE Shell.".to_string();
                    }
                    (Err(e), _) | (_, Err(e)) => {
                        self.status = format!("Erro ao salvar: {e}");
                    }
                }
            }
            Message::RequestResetConfirm => {
                self.confirm_reset = true;
            }
            Message::CancelResetConfirm => {
                self.confirm_reset = false;
            }
            Message::ConfirmResetDefaults => {
                self.confirm_reset = false;
                self.tokens = ThemeTokens::default();
                self.config = PenguinConfig::default();
                self.cached_theme = to_iced_theme(&self.tokens);
                let _ = self.tokens.save();
                let _ = self.config.save();
                let _ = send_command(&IpcCommand::ReloadConfig);
                self.status = "Configurações e tema restaurados para o padrão.".to_string();
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let tokens = &self.tokens;

        // Sidebar
        let sidebar = sidebar_panel(
            tokens,
            column![
                row![
                    icon(icons::penguin(), 18.0),
                    text("Preferências")
                        .size(15.5)
                        .font(bold_font(tokens))
                        .color(MAC_TEXT_PRIMARY),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                divider(),
                nav_item(
                    tokens,
                    "Aparência & Sistema",
                    self.tab == Tab::Appearance,
                    Message::SelectTab(Tab::Appearance),
                ),
                nav_item(
                    tokens,
                    "Barra & Dock",
                    self.tab == Tab::TopBarAndDock,
                    Message::SelectTab(Tab::TopBarAndDock),
                ),
                nav_item(
                    tokens,
                    "Sobre o PenguinDE",
                    self.tab == Tab::About,
                    Message::SelectTab(Tab::About),
                ),
                Space::new().height(Length::Fill),
                divider(),
                accent_button(tokens, "Aplicar no Shell", Message::SaveAndApply),
                secondary_button(tokens, "Restaurar Padrão…", Message::RequestResetConfirm),
            ]
            .spacing(10)
            .width(Length::Fixed(215.0))
            .height(Length::Fill),
        )
        .padding(16);

        let tab_content: Element<'_, Message> = match self.tab {
            Tab::Appearance => self.view_appearance(),
            Tab::TopBarAndDock => self.view_bar_and_dock(),
            Tab::About => self.view_about(),
        };

        let mut main_col = column![].spacing(14).width(Length::Fill);
        if self.confirm_reset {
            main_col = main_col.push(confirm_modal(
                tokens,
                "Restaurar todas as preferências para o padrão?",
                "Isso redefinirá a geometria dos painéis, altura da barra e o tema monocromático macOS Sequoia.",
                "Cancelar",
                Message::CancelResetConfirm,
                "Restaurar Padrão",
                Message::ConfirmResetDefaults,
            ));
        }
        main_col = main_col.push(tab_content);

        let footer = row![
            pill_badge(tokens, &self.tokens.name),
            text(&self.status)
                .size(12.0)
                .font(ui_font(tokens))
                .color(MAC_TEXT_MUTED),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let right_pane = column![
            scrollable(main_col)
                .width(Length::Fill)
                .height(Length::Fill),
            divider(),
            footer,
        ]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill);

        container(
            row![sidebar, right_pane]
                .spacing(18)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(18)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| window_surface(tokens))
        .into()
    }

    fn view_appearance(&self) -> Element<'_, Message> {
        let tokens = &self.tokens;

        let mut preset_row = row![].spacing(10);
        for preset in ThemeTokens::presets() {
            let is_active = preset.name == tokens.name;
            let p_bg = rgba(preset.surfaces.window_bg_rgba);
            let p_card = rgba(preset.surfaces.card_bg_rgba);
            let label = preset.name.clone();

            let card = button(
                column![
                    container(
                        row![
                            container(Space::new().width(16).height(16)).style(move |_| {
                                container::Style {
                                    background: Some(Background::Color(MAC_TEXT_PRIMARY)),
                                    border: Border {
                                        radius: 999.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }
                            }),
                            container(Space::new().width(28).height(14)).style(move |_| {
                                container::Style {
                                    background: Some(Background::Color(p_card)),
                                    border: Border {
                                        color: MAC_BORDER_HAIRLINE,
                                        width: 1.0,
                                        radius: 4.0.into(),
                                    },
                                    ..Default::default()
                                }
                            }),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding(10)
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p_bg)),
                        border: Border {
                            color: MAC_BORDER_HAIRLINE,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..Default::default()
                    }),
                    text(label)
                        .size(12.0)
                        .font(if is_active {
                            bold_font(tokens)
                        } else {
                            ui_font(tokens)
                        })
                        .color(if is_active {
                            MAC_TEXT_PRIMARY
                        } else {
                            MAC_TEXT_SECONDARY
                        }),
                ]
                .spacing(8)
                .width(Length::Fixed(148.0)),
            )
            .padding(10)
            .on_press(Message::ApplyPreset(preset))
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if is_active || hovered {
                        MAC_SURFACE_HOVER
                    } else {
                        MAC_SURFACE_CARD
                    })),
                    border: Border {
                        color: if is_active || hovered {
                            MAC_BORDER_HOVER
                        } else {
                            MAC_BORDER_HAIRLINE
                        },
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    ..Default::default()
                }
            });

            preset_row = preset_row.push(card);
        }

        let palette_info = row![
            container(Space::new().width(14).height(14)).style(|_| container::Style {
                background: Some(Background::Color(MAC_BLUE_NORMAL)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
            text("Azul Clássico macOS (#007AFF) — reservado exclusivamente para botões de ação primária e confirmação.")
                .size(12.5)
                .font(ui_font(tokens))
                .color(MAC_TEXT_SECONDARY),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut font_list = column![].spacing(8);
        for preset in FontPreset::ALL {
            let is_active = tokens.typography.font == preset;
            let badge_label = if is_active {
                "Ativa"
            } else if preset == FontPreset::Inter {
                "Padrão"
            } else {
                ""
            };
            let mut option_row = row![
                column![
                    text(preset.label())
                        .size(13.5)
                        .font(font_for(preset, Weight::Semibold))
                        .color(MAC_TEXT_PRIMARY),
                    text(preset.description())
                        .size(11.5)
                        .font(font_for(preset, Weight::Normal))
                        .color(MAC_TEXT_MUTED),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            if !badge_label.is_empty() {
                option_row = option_row.push(pill_badge(tokens, badge_label));
            }

            let option_btn = button(option_row)
                .padding([10, 14])
                .width(Length::Fill)
                .on_press(Message::SetFont(preset))
                .style(move |_, status| {
                    let hovered = matches!(status, button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if is_active || hovered {
                            MAC_SURFACE_HOVER
                        } else {
                            MAC_SURFACE_CARD
                        })),
                        border: Border {
                            color: if is_active {
                                MAC_BLUE_NORMAL
                            } else if hovered {
                                MAC_BORDER_HOVER
                            } else {
                                MAC_BORDER_HAIRLINE
                            },
                            width: if is_active { 1.5 } else { 1.0 },
                            radius: 10.0.into(),
                        },
                        ..Default::default()
                    }
                });

            font_list = font_list.push(option_btn);
        }

        column![
            section_header(
                tokens,
                "Aparência & Design System Monocromático",
                "Estética minimalista inspirada no macOS Sonoma / Sequoia com bordas hairline de 1px",
            ),
            glass_card(
                tokens,
                column![
                    row![
                        text("Tipografia da Interface")
                            .size(13.5)
                            .font(bold_font(tokens))
                            .color(MAC_TEXT_PRIMARY),
                        Space::new().width(Length::Fill),
                        pill_badge(tokens, tokens.typography.font.label()),
                    ]
                    .align_y(Alignment::Center),
                    text("Troca em tempo real no Settings e no Shell (Inter é a fonte padrão).")
                        .size(12.0)
                        .font(ui_font(tokens))
                        .color(MAC_TEXT_MUTED),
                    font_list,
                ]
                .spacing(10),
            ),
            glass_card(
                tokens,
                column![
                    text("Perfis Monocromáticos")
                        .size(13.5)
                        .font(bold_font(tokens))
                        .color(MAC_TEXT_PRIMARY),
                    scrollable(preset_row).direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::default()
                    )),
                ]
                .spacing(10),
            ),
            glass_card(
                tokens,
                column![
                    text("Ação Primária & Confirmação")
                        .size(13.5)
                        .font(bold_font(tokens))
                        .color(MAC_TEXT_PRIMARY),
                    palette_info,
                ]
                .spacing(8),
            ),
            glass_card(
                tokens,
                column![
                    slider_block(
                        tokens,
                        "Curvatura da Dock & Painéis",
                        format!("{:.0} px", tokens.radii.panel),
                        slider(
                            18.0..=22.0,
                            tokens.radii.panel.clamp(18.0, 22.0),
                            Message::SetPanelRadius,
                        )
                        .style(move |_, status| styled_slider(tokens, status)),
                    ),
                    slider_block(
                        tokens,
                        "Curvatura dos Cartões & Popovers",
                        format!("{:.0} px", tokens.radii.card),
                        slider(
                            8.0..=16.0,
                            tokens.radii.card.clamp(8.0, 16.0),
                            Message::SetCardRadius,
                        )
                        .style(move |_, status| styled_slider(tokens, status)),
                    ),
                ]
                .spacing(10),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_bar_and_dock(&self) -> Element<'_, Message> {
        let tokens = &self.tokens;

        column![
            section_header(
                tokens,
                "Barra Superior & Dock Flutuante",
                "Ajuste proporções enxutas (28px–32px), relógio e tamanho dos ícones",
            ),
            glass_card(
                tokens,
                column![
                    slider_block(
                        tokens,
                        "Altura da Barra Superior",
                        format!("{} px", self.config.top_bar.height.clamp(28, 32)),
                        slider(
                            28..=32,
                            self.config.top_bar.height.clamp(28, 32),
                            Message::SetTopBarHeight,
                        )
                        .style(move |_, status| styled_slider(tokens, status)),
                    ),
                    row![
                        column![
                            text("Exibir Segundos no Relógio")
                                .size(13.0)
                                .font(bold_font(tokens))
                                .color(MAC_TEXT_PRIMARY),
                            text(
                                "Desativar economiza ciclos de CPU acordando a cada 5s em vez de 1s"
                            )
                            .size(11.5)
                            .font(ui_font(tokens))
                            .color(MAC_TEXT_MUTED),
                        ]
                        .spacing(2),
                        Space::new().width(Length::Fill),
                        secondary_button(
                            tokens,
                            if self.config.top_bar.show_clock_seconds {
                                "Ativado (1s)"
                            } else {
                                "Econômico (5s)"
                            },
                            Message::ToggleClockSeconds,
                        ),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(12),
            ),
            glass_card(
                tokens,
                slider_block(
                    tokens,
                    "Tamanho dos Ícones da Dock",
                    format!("{} px", self.config.dock.icon_size),
                    slider(
                        36..=54,
                        self.config.dock.icon_size.clamp(36, 54),
                        Message::SetDockIconSize,
                    )
                    .style(move |_, status| styled_slider(tokens, status)),
                ),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_about(&self) -> Element<'_, Message> {
        let tokens = &self.tokens;
        column![
            section_header(
                tokens,
                "Sobre o PenguinDE",
                "Ambiente Desktop ultra-leve escrito em Rust 2024 + Iced 0.14 sobre o compositor rpila",
            ),
            glass_card(
                tokens,
                column![
                    row![
                        icon(icons::penguin(), 30.0),
                        column![
                            text("PenguinDE v0.1.0")
                                .size(15.5)
                                .font(bold_font(tokens))
                                .color(MAC_TEXT_PRIMARY),
                            text("Compositor: rpila (Wayland Layer-Shell)")
                                .size(12.5)
                                .font(ui_font(tokens))
                                .color(MAC_TEXT_MUTED),
                        ]
                        .spacing(2),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                    divider(),
                    text("Arquitetura orientada a performance extrema: zero polling ocioso, leitura direta de sysfs/procfs, cache de temas e ícones SVG em memória.")
                        .size(12.5)
                        .font(ui_font(tokens))
                        .color(MAC_TEXT_SECONDARY),
                ]
                .spacing(12),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn theme(&self) -> Theme {
        self.cached_theme.clone()
    }
}

fn slider_block<'a>(
    tokens: &'a ThemeTokens,
    label: &'a str,
    badge: String,
    slider_el: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![
        row![
            text(label)
                .size(13.0)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            pill_badge(tokens, badge),
        ]
        .align_y(Alignment::Center),
        slider_el.into(),
    ]
    .spacing(10)
    .into()
}

fn nav_item<'a>(
    tokens: &'a ThemeTokens,
    label: &'a str,
    active: bool,
    msg: Message,
) -> Element<'a, Message> {
    let txt = if active {
        MAC_TEXT_PRIMARY
    } else {
        MAC_TEXT_SECONDARY
    };

    sidebar_nav_button(
        text(label)
            .size(13.0)
            .font(if active {
                bold_font(tokens)
            } else {
                ui_font(tokens)
            })
            .color(txt),
        active,
        msg,
    )
    .padding([8, 12])
    .into()
}

fn main() -> iced::Result {
    penguimde_ui::configure_vulkan_only();
    let initial_tokens = ThemeTokens::load();
    let mut app = iced::application(SettingsApp::boot, SettingsApp::update, SettingsApp::view)
        .title("PenguinDE Settings")
        .theme(SettingsApp::theme)
        .default_font(ui_font(&initial_tokens));
    for font in BUNDLED_FONTS {
        app = app.font(font);
    }
    app.run()
}
