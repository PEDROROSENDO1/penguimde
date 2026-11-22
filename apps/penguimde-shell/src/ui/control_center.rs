use crate::system::hardware::{BluetoothDevice, HardwareStatus, WifiNetwork};
use crate::ui::{Message, PowerAction};
use iced::widget::{Space, button, column, container, row, scrollable, slider, text, text_input};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::components::{
    accent_button, confirm_modal, glass_card, pill_badge, progress_bar_f32, secondary_button,
};
use penguimde_ui::fonts::{bold_font, ui_font};
use penguimde_ui::icons::{self, icon};
use penguimde_ui::theme::{
    MAC_BLACK, MAC_BLUE_NORMAL, MAC_BORDER_HAIRLINE, MAC_BORDER_HOVER, MAC_SURFACE_ACTIVE,
    MAC_SURFACE_CARD, MAC_SURFACE_HOVER, MAC_TEXT_MUTED, MAC_TEXT_PRIMARY, MAC_TEXT_SECONDARY,
    ghost_button, popover_surface, primary_button, styled_input, styled_slider,
};

pub const WIFI_PASSWORD_INPUT_ID: &str = "penguimde_cc_wifi_password";

pub struct ControlCenterProps<'a> {
    pub tokens: &'a ThemeTokens,
    pub hw: &'a HardwareStatus,
    pub pending_power: Option<PowerAction>,
    pub top_bar_height: u32,
    pub anim_progress: f32,
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub wifi_expanded: bool,
    pub wifi_networks: &'a [WifiNetwork],
    pub wifi_scanning: bool,
    pub wifi_connecting_ssid: Option<&'a str>,
    pub wifi_selected_ssid: Option<&'a str>,
    pub wifi_password: &'a str,
    pub wifi_status_msg: Option<&'a str>,
    pub bt_expanded: bool,
    pub bt_devices: &'a [BluetoothDevice],
    pub bt_scanning: bool,
    pub bt_connecting_mac: Option<&'a str>,
    pub bt_status_msg: Option<&'a str>,
}

pub fn view<'a>(props: ControlCenterProps<'a>) -> Element<'a, Message> {
    let ControlCenterProps {
        tokens,
        hw,
        pending_power,
        top_bar_height,
        anim_progress,
        cpu_pct,
        ram_pct,
        wifi_expanded,
        wifi_networks,
        wifi_scanning,
        wifi_connecting_ssid,
        wifi_selected_ssid,
        wifi_password,
        wifi_status_msg,
        bt_expanded,
        bt_devices,
        bt_scanning,
        bt_connecting_mac,
        bt_status_msg,
    } = props;
    let header = row![
        row![
            icon(icons::sliders(), 15.0),
            text("Central de Controle")
                .size(14.5)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        Space::new().width(Length::Fill),
        secondary_button(
            tokens,
            "Desligar…",
            Message::RequestPowerConfirm(PowerAction::PowerOff),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut content = column![header].spacing(10).width(Length::Fill);

    // If a power confirmation was requested inside Control Center, display a clean macOS Alert/Sheet modal
    if let Some(action) = pending_power {
        content = content.push(confirm_modal(
            tokens,
            action.modal_title(),
            action.modal_description(),
            "Cancelar",
            Message::TogglePowerConfirm,
            action.confirm_label(),
            Message::SystemPower(action.systemctl_arg()),
        ));
    }

    // 1. Connectivity & Power Quick Tiles (Wi-Fi & Bluetooth expandable + Energy Profile)
    let wifi_sub = if !hw.wifi_enabled {
        "Desativado".to_string()
    } else {
        hw.wifi_ssid
            .clone()
            .unwrap_or_else(|| "Conectado".to_string())
    };
    let bt_sub = if !hw.bt_enabled {
        "Inativo".to_string()
    } else {
        hw.bt_connected_name
            .clone()
            .unwrap_or_else(|| "Ativo".to_string())
    };
    let profile_sub = match hw.power_profile.as_str() {
        "performance" => "Desempenho",
        "power-saver" => "Economia",
        _ => "Balanceado",
    };

    let connectivity_row = row![
        expandable_tile(
            tokens,
            icons::wifi(),
            "Wi-Fi",
            wifi_sub,
            hw.wifi_enabled,
            wifi_expanded,
            Message::ToggleWifi,
            Message::ToggleWifiExpand,
        ),
        expandable_tile(
            tokens,
            icons::bluetooth(),
            "Bluetooth",
            bt_sub,
            hw.bt_enabled,
            bt_expanded,
            Message::ToggleBluetooth,
            Message::ToggleBluetoothExpand,
        ),
    ]
    .spacing(8)
    .width(Length::Fill);
    content = content.push(connectivity_row);

    if wifi_expanded {
        content = content.push(wifi_manager_card(
            tokens,
            hw.wifi_enabled,
            wifi_networks,
            wifi_scanning,
            wifi_connecting_ssid,
            wifi_selected_ssid,
            wifi_password,
            wifi_status_msg,
        ));
    } else if bt_expanded {
        content = content.push(bluetooth_manager_card(
            tokens,
            hw.bt_enabled,
            bt_devices,
            bt_scanning,
            bt_connecting_mac,
            bt_status_msg,
        ));
    }

    content = content.push(quick_tile(
        tokens,
        icons::zap(),
        "Energia",
        profile_sub,
        hw.power_profile == "performance",
        Message::CyclePowerProfile,
    ));

    // 2. Volume Slider (0..150%)
    let vol_ic = crate::ui::volume_icon(hw);
    let audio_card = glass_card(
        tokens,
        column![
            row![
                icon(vol_ic, 14.5),
                text("Som")
                    .size(13.0)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                pill_badge(
                    tokens,
                    if hw.muted {
                        "Mudo".to_string()
                    } else {
                        format!("{}%", hw.volume_pct)
                    },
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                slider(0..=150, hw.volume_pct.min(150), Message::SetVolume)
                    .width(Length::Fill)
                    .style(move |_, status| styled_slider(tokens, status)),
                secondary_button(
                    tokens,
                    if hw.muted { "Ativar" } else { "Mudo" },
                    Message::ToggleMute,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    );
    content = content.push(audio_card);

    // 3. Brightness Slider (5..100%)
    let bright_card = glass_card(
        tokens,
        column![
            row![
                icon(icons::sun(), 14.5),
                text("Brilho da Tela")
                    .size(13.0)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                pill_badge(tokens, format!("{}%", hw.brightness_pct)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            slider(
                5..=100,
                hw.brightness_pct.clamp(5, 100),
                Message::SetBrightness
            )
            .width(Length::Fill)
            .style(move |_, status| styled_slider(tokens, status)),
        ]
        .spacing(8),
    );
    content = content.push(bright_card);

    // 4. Media Player Card (MPRIS)
    let media_title = if hw.media_available && !hw.media_title.is_empty() {
        hw.media_title.chars().take(25).collect::<String>()
    } else {
        "Nenhuma mídia ativa".to_string()
    };
    let media_sub = if hw.media_available && !hw.media_artist.is_empty() {
        hw.media_artist.chars().take(28).collect::<String>()
    } else {
        "MPRIS / Reprodutor do Sistema".to_string()
    };
    let media_card = glass_card(
        tokens,
        row![
            column![
                text(media_title)
                    .size(13.0)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
                text(media_sub)
                    .size(11.5)
                    .font(ui_font(tokens))
                    .color(MAC_TEXT_MUTED),
            ]
            .spacing(3)
            .width(Length::Fill),
            secondary_button(tokens, "⏮", Message::MediaAction("previous")),
            secondary_button(
                tokens,
                if hw.media_playing { "⏸" } else { "▶" },
                Message::MediaAction("play-pause"),
            ),
            secondary_button(tokens, "⏭", Message::MediaAction("next")),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    );
    content = content.push(media_card);

    // 5. System Telemetry Card (CPU & RAM with monochrome gauges)
    let telemetry_card = glass_card(
        tokens,
        column![
            row![
                column![
                    row![
                        text("CPU")
                            .size(11.5)
                            .font(bold_font(tokens))
                            .color(MAC_TEXT_MUTED),
                        Space::new().width(Length::Fill),
                        text(format!("{}%", cpu_pct.round() as u32))
                            .size(12.5)
                            .font(bold_font(tokens))
                            .color(MAC_TEXT_PRIMARY),
                    ],
                    progress_bar_f32(cpu_pct),
                ]
                .spacing(5)
                .width(Length::Fill),
                column![
                    row![
                        text("RAM")
                            .size(11.5)
                            .font(bold_font(tokens))
                            .color(MAC_TEXT_MUTED),
                        Space::new().width(Length::Fill),
                        text(format!("{:.1}/{:.0} GB", hw.ram_used_gb, hw.ram_total_gb))
                            .size(12.0)
                            .font(bold_font(tokens))
                            .color(MAC_TEXT_PRIMARY),
                    ],
                    progress_bar_f32(ram_pct),
                ]
                .spacing(5)
                .width(Length::Fill),
            ]
            .spacing(12),
        ],
    );
    content = content.push(telemetry_card);

    // 6. Footer Actions (Session & Preferences)
    content = content.push(
        row![
            secondary_button(
                tokens,
                "Suspender",
                Message::RequestPowerConfirm(PowerAction::Suspend),
            ),
            secondary_button(
                tokens,
                "Reiniciar",
                Message::RequestPowerConfirm(PowerAction::Reboot),
            ),
            Space::new().width(Length::Fill),
            accent_button(tokens, "Preferências", Message::OpenSettings),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );

    let panel = container(scrollable(content))
        .padding(14)
        .width(Length::Fixed(388.0))
        .max_height(600.0)
        .style(move |_| popover_surface(tokens));

    crate::ui::backdrop_popup(
        panel,
        Alignment::End,
        Alignment::Start,
        iced::Padding {
            top: top_bar_height as f32 + 4.0,
            right: 8.0,
            bottom: 0.0,
            left: 0.0,
        },
        anim_progress,
    )
}

#[allow(clippy::too_many_arguments)]
fn expandable_tile<'a>(
    tokens: &'a ThemeTokens,
    svg_handle: &'static iced::widget::svg::Handle,
    title: &'a str,
    subtitle: impl Into<String>,
    active: bool,
    expanded: bool,
    on_toggle_radio: Message,
    on_toggle_expand: Message,
) -> Element<'a, Message> {
    let sub = truncate_compact(&subtitle.into(), 14);
    let chev = if expanded {
        icons::chevron_left()
    } else {
        icons::chevron_right()
    };

    let radio_btn = button(
        row![
            container(icon(svg_handle, 14.5))
                .width(Length::Fixed(28.0))
                .height(Length::Fixed(28.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(if active {
                        MAC_BLUE_NORMAL
                    } else {
                        MAC_SURFACE_ACTIVE
                    })),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            column![
                text(title)
                    .size(12.5)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
                text(sub)
                    .size(11.0)
                    .font(ui_font(tokens))
                    .color(if active {
                        MAC_TEXT_SECONDARY
                    } else {
                        MAC_TEXT_MUTED
                    }),
            ]
            .spacing(1),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 8.0,
        bottom: 8.0,
        left: 10.0,
        right: 4.0,
    })
    .width(Length::Fill)
    .on_press(on_toggle_radio)
    .style(|_, status| button::Style {
        background: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(Background::Color(MAC_SURFACE_HOVER))
        } else {
            None
        },
        text_color: MAC_TEXT_PRIMARY,
        border: Border {
            radius: 9.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    let expand_btn = button(
        container(icon(chev, 12.0))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .padding(2)
    .on_press(on_toggle_expand)
    .style(move |_, status| {
        let hot = expanded || matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hot {
                MAC_SURFACE_ACTIVE
            } else {
                MAC_SURFACE_HOVER
            })),
            text_color: MAC_TEXT_PRIMARY,
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });

    container(
        row![radio_btn, expand_btn]
            .spacing(4)
            .align_y(Alignment::Center)
            .padding(Padding {
                top: 0.0,
                bottom: 0.0,
                left: 0.0,
                right: 8.0,
            }),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(if active {
            MAC_SURFACE_HOVER
        } else {
            MAC_SURFACE_CARD
        })),
        border: Border {
            color: if active || expanded {
                MAC_BORDER_HOVER
            } else {
                MAC_BORDER_HAIRLINE
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        snap: true,
        ..Default::default()
    })
    .into()
}

#[allow(clippy::too_many_arguments)]
fn wifi_manager_card<'a>(
    tokens: &'a ThemeTokens,
    wifi_enabled: bool,
    networks: &'a [WifiNetwork],
    scanning: bool,
    connecting_ssid: Option<&'a str>,
    selected_ssid: Option<&'a str>,
    password: &'a str,
    status_msg: Option<&'a str>,
) -> Element<'a, Message> {
    let mut body = manager_card_header(
        tokens,
        "Redes Wi-Fi",
        "Atualizar",
        scanning,
        status_msg,
        Message::WifiRescan,
    );

    if !wifi_enabled {
        return radio_disabled_card(
            tokens,
            body,
            "Wi-Fi desativado.",
            "Ativar Wi-Fi",
            Message::ToggleWifi,
        );
    }

    if let Some(target_ssid) = selected_ssid {
        let target_owned = target_ssid.to_string();
        let pwd_owned = password.to_string();
        let prompt = container(
            column![
                text(format!("Senha para \"{target_ssid}\""))
                    .size(11.5)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
                text_input("Digite a senha da rede", password)
                    .id(WIFI_PASSWORD_INPUT_ID)
                    .secure(true)
                    .size(12.0)
                    .font(ui_font(tokens))
                    .padding([6, 10])
                    .on_input(Message::WifiPasswordChanged)
                    .on_submit(Message::WifiConnect {
                        ssid: target_owned.clone(),
                        password: Some(pwd_owned.clone()),
                    })
                    .style(move |_, status| styled_input(tokens, status)),
                row![
                    compact_pill_button(
                        tokens,
                        "Conectar",
                        true,
                        Message::WifiConnect {
                            ssid: target_owned,
                            password: Some(pwd_owned),
                        },
                    ),
                    compact_pill_button(tokens, "Cancelar", false, Message::WifiCancelPassword),
                ]
                .spacing(6),
            ]
            .spacing(6),
        )
        .padding(8)
        .style(|_| container::Style {
            background: Some(Background::Color(MAC_SURFACE_HOVER)),
            border: Border {
                color: MAC_BORDER_HAIRLINE,
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        });
        body = body.push(prompt);
    }

    let mut list_col = column![].spacing(4).width(Length::Fill);
    if networks.is_empty() && !scanning {
        list_col = list_col.push(
            text("Nenhuma rede encontrada. Clique em Atualizar.")
                .size(11.0)
                .font(ui_font(tokens))
                .color(MAC_TEXT_MUTED),
        );
    }

    for net in networks {
        let is_connecting = connecting_ssid == Some(net.ssid.as_str());
        let secured = !net.security.is_empty() && net.security != "--";
        let meta = if is_connecting {
            "Conectando...".to_string()
        } else if net.active {
            format!("Conectado • {}%", net.signal)
        } else if net.saved {
            format!("Salva • {}%", net.signal)
        } else if secured {
            format!("Protegida • {}%", net.signal)
        } else {
            format!("Aberta • {}%", net.signal)
        };

        let mut actions = row![].spacing(4).align_y(Alignment::Center);
        if net.active {
            actions = actions.push(compact_pill_button(
                tokens,
                "Desconectar",
                false,
                Message::WifiDisconnect(net.ssid.clone()),
            ));
            actions = actions.push(compact_pill_button(
                tokens,
                "Esquecer",
                false,
                Message::WifiForget(net.ssid.clone()),
            ));
        } else if net.saved {
            actions = actions.push(compact_pill_button(
                tokens,
                "Conectar",
                true,
                Message::WifiConnect {
                    ssid: net.ssid.clone(),
                    password: None,
                },
            ));
            actions = actions.push(compact_pill_button(
                tokens,
                "Editar",
                false,
                Message::WifiSelectForPassword(net.ssid.clone()),
            ));
            actions = actions.push(compact_pill_button(
                tokens,
                "Esquecer",
                false,
                Message::WifiForget(net.ssid.clone()),
            ));
        } else {
            let connect_msg = if secured {
                Message::WifiSelectForPassword(net.ssid.clone())
            } else {
                Message::WifiConnect {
                    ssid: net.ssid.clone(),
                    password: None,
                }
            };
            actions = actions.push(compact_pill_button(tokens, "Conectar", true, connect_msg));
        }

        list_col = list_col.push(manager_item_row(
            tokens,
            icons::wifi(),
            truncate_compact(&net.ssid, 15),
            meta,
            net.active,
            actions,
        ));
    }

    body = body.push(container(scrollable(list_col)).max_height(170.0));
    glass_card(tokens, body).into()
}

fn bluetooth_manager_card<'a>(
    tokens: &'a ThemeTokens,
    bt_enabled: bool,
    devices: &'a [BluetoothDevice],
    scanning: bool,
    connecting_mac: Option<&'a str>,
    status_msg: Option<&'a str>,
) -> Element<'a, Message> {
    let mut body = manager_card_header(
        tokens,
        "Dispositivos Bluetooth",
        "Buscar",
        scanning,
        status_msg,
        Message::BluetoothRescan,
    );

    if !bt_enabled {
        return radio_disabled_card(
            tokens,
            body,
            "Bluetooth desativado.",
            "Ativar Bluetooth",
            Message::ToggleBluetooth,
        );
    }

    let mut list_col = column![].spacing(4).width(Length::Fill);
    if devices.is_empty() && !scanning {
        list_col = list_col.push(
            text("Nenhum dispositivo encontrado. Clique em Buscar.")
                .size(11.0)
                .font(ui_font(tokens))
                .color(MAC_TEXT_MUTED),
        );
    }

    for dev in devices {
        let is_connecting = connecting_mac == Some(dev.mac.as_str());
        let meta = if is_connecting {
            "Conectando...".to_string()
        } else if dev.connected {
            "Conectado".to_string()
        } else if dev.paired {
            "Pareado".to_string()
        } else {
            dev.mac.clone()
        };

        let mut actions = row![].spacing(4).align_y(Alignment::Center);
        if dev.connected {
            actions = actions.push(compact_pill_button(
                tokens,
                "Desconectar",
                false,
                Message::BluetoothDisconnect(dev.mac.clone()),
            ));
            actions = actions.push(compact_pill_button(
                tokens,
                "Esquecer",
                false,
                Message::BluetoothForget(dev.mac.clone()),
            ));
        } else {
            actions = actions.push(compact_pill_button(
                tokens,
                "Conectar",
                true,
                Message::BluetoothConnect(dev.mac.clone()),
            ));
            if dev.paired {
                actions = actions.push(compact_pill_button(
                    tokens,
                    "Esquecer",
                    false,
                    Message::BluetoothForget(dev.mac.clone()),
                ));
            }
        }

        list_col = list_col.push(manager_item_row(
            tokens,
            icons::bluetooth(),
            truncate_compact(&dev.name, 16),
            meta,
            dev.connected,
            actions,
        ));
    }

    body = body.push(container(scrollable(list_col)).max_height(170.0));
    glass_card(tokens, body).into()
}

fn manager_card_header<'a>(
    tokens: &'a ThemeTokens,
    title: &'a str,
    action_label: &'a str,
    scanning: bool,
    status_msg: Option<&'a str>,
    on_action: Message,
) -> iced::widget::Column<'a, Message> {
    let header_action: Element<'a, Message> = if scanning {
        text("Buscando...")
            .size(11.0)
            .font(ui_font(tokens))
            .color(MAC_TEXT_MUTED)
            .into()
    } else {
        compact_pill_button(tokens, action_label, false, on_action)
    };

    let mut body = column![
        row![
            text(title)
                .size(12.5)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            header_action,
        ]
        .align_y(Alignment::Center)
    ]
    .spacing(8);

    if let Some(msg) = status_msg {
        body = body.push(
            text(msg)
                .size(11.0)
                .font(ui_font(tokens))
                .color(MAC_TEXT_SECONDARY),
        );
    }

    body
}

fn radio_disabled_card<'a>(
    tokens: &'a ThemeTokens,
    mut body: iced::widget::Column<'a, Message>,
    disabled_label: &'a str,
    enable_label: &'a str,
    on_enable: Message,
) -> Element<'a, Message> {
    body = body.push(
        row![
            text(disabled_label)
                .size(11.5)
                .font(ui_font(tokens))
                .color(MAC_TEXT_MUTED),
            Space::new().width(Length::Fill),
            compact_pill_button(tokens, enable_label, true, on_enable),
        ]
        .align_y(Alignment::Center),
    );
    glass_card(tokens, body).into()
}

fn manager_item_row<'a>(
    tokens: &'a ThemeTokens,
    svg_handle: &'static iced::widget::svg::Handle,
    title: String,
    meta: String,
    active: bool,
    actions: iced::widget::Row<'a, Message>,
) -> Element<'a, Message> {
    container(
        row![
            icon(svg_handle, 13.0),
            column![
                text(title)
                    .size(12.0)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
                text(meta)
                    .size(10.5)
                    .font(ui_font(tokens))
                    .color(MAC_TEXT_MUTED),
            ]
            .spacing(1)
            .width(Length::Fill),
            actions,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([6, 8])
    .style(move |_| container::Style {
        background: Some(Background::Color(if active {
            MAC_SURFACE_ACTIVE
        } else {
            MAC_SURFACE_CARD
        })),
        border: Border {
            color: if active {
                MAC_BLUE_NORMAL
            } else {
                MAC_BORDER_HAIRLINE
            },
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn compact_pill_button<'a>(
    tokens: &'a ThemeTokens,
    label: &'a str,
    accent: bool,
    msg: Message,
) -> Element<'a, Message> {
    button(
        text(label)
            .size(11.0)
            .font(bold_font(tokens))
            .color(MAC_TEXT_PRIMARY),
    )
    .padding([4, 9])
    .on_press(msg)
    .style(move |_, status| {
        if accent {
            primary_button(tokens, status)
        } else {
            ghost_button(tokens, status)
        }
    })
    .into()
}

fn truncate_compact(raw: &str, max_chars: usize) -> String {
    let mut chars = raw.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", head.trim_end())
    } else {
        head
    }
}

fn quick_tile<'a>(
    tokens: &'a ThemeTokens,
    svg_handle: &'static iced::widget::svg::Handle,
    title: &'a str,
    subtitle: impl Into<String>,
    active: bool,
    msg: Message,
) -> Element<'a, Message> {
    let sub = truncate_compact(&subtitle.into(), 18);

    button(
        row![
            icon(svg_handle, 14.5),
            text(title)
                .size(12.5)
                .font(bold_font(tokens))
                .color(if active {
                    MAC_TEXT_PRIMARY
                } else {
                    MAC_TEXT_SECONDARY
                }),
            Space::new().width(Length::Fill),
            text(sub)
                .size(11.5)
                .font(ui_font(tokens))
                .color(if active {
                    MAC_TEXT_SECONDARY
                } else {
                    MAC_TEXT_MUTED
                }),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([9, 11])
    .width(Length::Fill)
    .on_press(msg)
    .style(move |_, status| {
        let is_hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            if is_hovered {
                MAC_SURFACE_ACTIVE
            } else {
                MAC_SURFACE_HOVER
            }
        } else if is_hovered {
            MAC_SURFACE_HOVER
        } else {
            MAC_SURFACE_CARD
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { MAC_BLACK } else { MAC_TEXT_PRIMARY },
            border: Border {
                color: if active || is_hovered {
                    MAC_BORDER_HOVER
                } else {
                    MAC_BORDER_HAIRLINE
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            snap: true,
            ..Default::default()
        }
    })
    .into()
}
