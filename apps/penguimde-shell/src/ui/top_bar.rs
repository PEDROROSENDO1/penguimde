use crate::system::hardware::HardwareStatus;
use crate::ui::{GlobalMenuKind, Message, PowerAction};
use crate::wm::WindowInfo;
use chrono::{Datelike, Local, NaiveDate};
use iced::widget::{Space, button, column, container, row, slider, text};
use iced::{Alignment, Background, Border, Color, Element, Length};
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::components::{
    accent_button, divider, glass_card, pill_badge, popover_panel, progress_bar_f32,
    secondary_button,
};
use penguimde_ui::fonts::{bold_font, ui_font};
use penguimde_ui::icons::{self, icon};
use penguimde_ui::theme::{
    MAC_BLACK, MAC_GREEN_NORMAL, MAC_SURFACE_ACTIVE,
    MAC_SURFACE_HOVER, MAC_TEXT_MUTED, MAC_TEXT_PRIMARY, MAC_TEXT_SECONDARY, menu_item_button,
    styled_slider, top_bar_surface,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppProfile {
    Terminal,
    Browser,
    CodeEditor,
    FileManager,
    Generic,
}

pub fn detect_profile(win: Option<&WindowInfo>) -> AppProfile {
    let Some(w) = win else {
        return AppProfile::Generic;
    };
    let id = w.app_id.to_lowercase();
    if id.contains("foot")
        || id.contains("kitty")
        || id.contains("alacritty")
        || id.contains("wezterm")
        || id.contains("ghostty")
    {
        AppProfile::Terminal
    } else if id.contains("firefox")
        || id.contains("chrom")
        || id.contains("brave")
        || id.contains("zen")
    {
        AppProfile::Browser
    } else if id.contains("code") || id.contains("zed") || id.contains("nvim") {
        AppProfile::CodeEditor
    } else if id.contains("files")
        || id.contains("nautilus")
        || id.contains("thunar")
        || id.contains("dolphin")
    {
        AppProfile::FileManager
    } else {
        AppProfile::Generic
    }
}

pub fn active_app_label(win: Option<&WindowInfo>) -> String {
    let Some(w) = win else {
        return "PenguinDE".to_string();
    };
    let raw = if !w.app_id.is_empty() {
        w.app_id.split('.').next_back().unwrap_or(&w.app_id)
    } else if !w.title.is_empty() {
        &w.title
    } else {
        "PenguinDE"
    };
    let mut chars = raw.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "PenguinDE".to_string(),
    }
}

pub fn menu_labels(profile: AppProfile) -> [(&'static str, GlobalMenuKind); 5] {
    match profile {
        AppProfile::Terminal => [
            ("Shell", GlobalMenuKind::File),
            ("Editar", GlobalMenuKind::Edit),
            ("Visualizar", GlobalMenuKind::View),
            ("Janela", GlobalMenuKind::Window),
            ("Ajuda", GlobalMenuKind::Help),
        ],
        AppProfile::Browser => [
            ("Arquivo", GlobalMenuKind::File),
            ("Editar", GlobalMenuKind::Edit),
            ("Exibir", GlobalMenuKind::View),
            ("Janela", GlobalMenuKind::Window),
            ("Ajuda", GlobalMenuKind::Help),
        ],
        AppProfile::CodeEditor => [
            ("Arquivo", GlobalMenuKind::File),
            ("Editar", GlobalMenuKind::Edit),
            ("Executar", GlobalMenuKind::View),
            ("Janela", GlobalMenuKind::Window),
            ("Ajuda", GlobalMenuKind::Help),
        ],
        _ => [
            ("Arquivo", GlobalMenuKind::File),
            ("Editar", GlobalMenuKind::Edit),
            ("Visualizar", GlobalMenuKind::View),
            ("Janela", GlobalMenuKind::Window),
            ("Ajuda", GlobalMenuKind::Help),
        ],
    }
}

pub fn view(
    tokens: std::sync::Arc<ThemeTokens>,
    hw: &HardwareStatus,
    clock_str: &str,
    profile: AppProfile,
    app_name: &str,
    active_menu: Option<GlobalMenuKind>,
    cc_open: bool,
) -> Element<'static, Message> {

    // 1. LEFT: Brand Icon + Active App Name (Semibold) + Global Menu Bar + Workspace Switcher Pills
    let sys_active = active_menu == Some(GlobalMenuKind::System);
    let brand_btn = bar_element_pill(
        row![icon(icons::penguin(), 14.0)]
            .align_y(Alignment::Center)
            .padding([1, 2]),
        sys_active,
        Message::OpenGlobalMenu(GlobalMenuKind::System),
    );

    let mut left = row![
        brand_btn,
        container(
            text(app_name.to_owned())
                .size(12.5)
                .font(bold_font(&tokens))
                .color(MAC_TEXT_PRIMARY),
        )
        .padding([2, 6]),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    for (label, kind) in menu_labels(profile) {
        left = left.push(bar_text_pill(
            &tokens,
            label,
            active_menu == Some(kind),
            Message::OpenGlobalMenu(kind),
        ));
    }

    // 2. CENTER: Clock & Date (clickable for Calendar)
    let center = bar_text_pill(
        &tokens,
        clock_str,
        active_menu == Some(GlobalMenuKind::Calendar),
        Message::OpenGlobalMenu(GlobalMenuKind::Calendar),
    );

    // 3. RIGHT: Media Pill -> Volume -> Brightness -> Battery -> Control Center
    let mut right = row![].spacing(4).align_y(Alignment::Center);

    if hw.media_available && !hw.media_title.is_empty() {
        let short_t = if hw.media_title.chars().count() > 18 {
            format!("{}…", hw.media_title.chars().take(17).collect::<String>())
        } else {
            hw.media_title.clone()
        };
        let media_icon = if hw.media_playing {
            icons::pause()
        } else {
            icons::play()
        };
        right = right.push(bar_element_pill(
            row![
                icon(media_icon, 12.0),
                text(short_t)
                    .size(12.0)
                    .font(ui_font(&tokens))
                    .color(MAC_TEXT_SECONDARY),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            false,
            Message::MediaAction("play-pause"),
        ));
    }

    let vol_icon = crate::ui::volume_icon(hw);
    let vol_str = if hw.muted {
        "Mudo".to_string()
    } else {
        format!("{}%", hw.volume_pct)
    };
    right = right.push(bar_element_pill(
        row![
            icon(vol_icon, 13.0),
            text(vol_str)
                .size(12.0)
                .font(ui_font(&tokens))
                .color(MAC_TEXT_PRIMARY),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
        active_menu == Some(GlobalMenuKind::Volume),
        Message::OpenGlobalMenu(GlobalMenuKind::Volume),
    ));

    right = right.push(bar_element_pill(
        row![
            icon(icons::sun(), 13.0),
            text(format!("{}%", hw.brightness_pct))
                .size(12.0)
                .font(ui_font(&tokens))
                .color(MAC_TEXT_PRIMARY),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
        active_menu == Some(GlobalMenuKind::Brightness),
        Message::OpenGlobalMenu(GlobalMenuKind::Brightness),
    ));

    if let Some(bat) = hw.battery_pct {
        let (bat_ic, text_color) = if hw.battery_charging {
            (icons::battery_charging_green(), MAC_GREEN_NORMAL)
        } else {
            (icons::battery(), MAC_TEXT_PRIMARY)
        };
        right = right.push(bar_element_pill(
            row![
                icon(bat_ic, 14.0),
                text(format!("{bat}%"))
                    .size(12.0)
                    .font(ui_font(&tokens))
                    .color(text_color),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            active_menu == Some(GlobalMenuKind::Battery),
            Message::OpenGlobalMenu(GlobalMenuKind::Battery),
        ));
    }

    right = right.push(bar_element_pill(
        row![icon(icons::sliders(), 13.5)]
            .padding([1, 2])
            .align_y(Alignment::Center),
        cc_open,
        Message::ToggleControlCenter,
    ));

    let left_box = container(left)
        .width(Length::FillPortion(1))
        .align_x(Alignment::Start)
        .align_y(Alignment::Center);
    let center_box = container(center)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);
    let right_box = container(right)
        .width(Length::FillPortion(1))
        .align_x(Alignment::End)
        .align_y(Alignment::Center);

    let bar = row![left_box, center_box, right_box]
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .height(Length::Fill);

    // Top bar horizontal breathing room: padding [4, 14] per macOS spec
    let bar_content = container(bar)
        .padding([4, 14])
        .width(Length::Fill)
        .height(Length::Fill);

    let bottom_border = divider();

    container(
        column![bar_content, bottom_border]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_| top_bar_surface(&tokens))
    .into()
}

fn bar_text_pill<'a>(
    tokens: &ThemeTokens,
    label: impl Into<String>,
    active: bool,
    msg: Message,
) -> Element<'a, Message> {
    bar_element_pill(
        text(label.into())
            .size(12.5)
            .font(ui_font(tokens))
            .color(MAC_TEXT_PRIMARY),
        active,
        msg,
    )
}

fn bar_element_pill<'a>(
    content: impl Into<Element<'a, Message>>,
    active: bool,
    msg: Message,
) -> Element<'a, Message> {
    button(content)
        .padding([3, 8])
        .on_press(msg)
        .style(move |_, status| {
            let bg = if active {
                Some(Background::Color(MAC_SURFACE_ACTIVE))
            } else if matches!(status, button::Status::Hovered) {
                Some(Background::Color(MAC_SURFACE_HOVER))
            } else if matches!(status, button::Status::Pressed) {
                Some(Background::Color(MAC_SURFACE_ACTIVE))
            } else {
                None
            };
            button::Style {
                background: bg,
                text_color: MAC_TEXT_PRIMARY,
                border: Border {
                    radius: 6.0.into(),
                    ..Default::default()
                },
                snap: true,
                ..Default::default()
            }
        })
        .into()
}

pub fn dropdown_view<'a>(
    tokens: &'a ThemeTokens,
    kind: GlobalMenuKind,
    active_win: Option<&'a WindowInfo>,
    active_profile: AppProfile,
    hw: &'a HardwareStatus,
    top_bar_height: u32,
    anim_progress: f32,
) -> Element<'a, Message> {
    let top = top_bar_height as f32 + 4.0;
    let (card, align_x, padding) = match kind {
        GlobalMenuKind::Calendar => (
            calendar_popup(tokens),
            Alignment::Center,
            iced::Padding { top, right: 0.0, bottom: 0.0, left: 0.0 },
        ),
        GlobalMenuKind::Volume => (
            volume_popup(tokens, hw),
            Alignment::End,
            iced::Padding { top, right: 110.0, bottom: 0.0, left: 0.0 },
        ),
        GlobalMenuKind::Brightness => (
            brightness_popup(tokens, hw),
            Alignment::End,
            iced::Padding { top, right: 55.0, bottom: 0.0, left: 0.0 },
        ),
        GlobalMenuKind::Battery => (
            battery_popup(tokens, hw),
            Alignment::End,
            iced::Padding { top, right: 32.0, bottom: 0.0, left: 0.0 },
        ),
        _ => {
            let left = match kind {
                GlobalMenuKind::System => 12.0,
                GlobalMenuKind::File => 112.0,
                GlobalMenuKind::Edit => 172.0,
                GlobalMenuKind::View => 228.0,
                GlobalMenuKind::Window => 300.0,
                GlobalMenuKind::Help => 358.0,
                _ => 12.0,
            };
            (
                global_menu_list(tokens, kind, active_win, active_profile),
                Alignment::Start,
                iced::Padding { top, right: 0.0, bottom: 0.0, left },
            )
        }
    };

    crate::ui::backdrop_popup(card, align_x, Alignment::Start, padding, anim_progress)
}

fn global_menu_list<'a>(
    tokens: &'a ThemeTokens,
    kind: GlobalMenuKind,
    active_win: Option<&'a WindowInfo>,
    profile: AppProfile,
) -> Element<'a, Message> {
    let focused_id = active_win.map(|w| w.id.clone());

    let items: Vec<(&'static str, &'static str, Message)> = match kind {
        GlobalMenuKind::System => vec![
            ("Sobre o PenguinDE", "", Message::OpenSettings),
            ("Preferências do Sistema...", "⌘,", Message::OpenSettings),
            ("Launchpad de Aplicativos", "Super", Message::ToggleLaunchpad),
            ("Visão Geral (Mission Control)", "F3", Message::ToggleOverview),
            ("Recarregar Tema & Config", "⌘R", Message::ReloadThemeAndConfig),
            ("Suspender Sessão...", "", Message::RequestPowerConfirm(PowerAction::Suspend)),
            ("Reiniciar...", "", Message::RequestPowerConfirm(PowerAction::Reboot)),
            ("Desligar...", "", Message::RequestPowerConfirm(PowerAction::PowerOff)),
        ],
        GlobalMenuKind::File => match profile {
            AppProfile::Terminal => vec![
                ("Nova Janela do Terminal", "⌘N", Message::LaunchApp("foot".to_string())),
                ("Gerenciador de Arquivos", "⌘O", Message::LaunchApp("penguimde-files".to_string())),
                ("Fechar Janela", "⌘W", close_msg(focused_id.as_deref().map(str::to_string))),
            ],
            _ => vec![
                ("Abrir Launchpad", "Super", Message::ToggleLaunchpad),
                ("Gerenciador de Arquivos", "⌘O", Message::LaunchApp("penguimde-files".to_string())),
                ("Fechar Janela Ativa", "⌘W", close_msg(focused_id.as_deref().map(str::to_string))),
            ],
        },
        GlobalMenuKind::Edit => vec![
            ("Preferências de Aparência...", "⌘,", Message::OpenSettings),
            ("Recarregar Tokens Visuais", "⌘R", Message::ReloadThemeAndConfig),
        ],
        GlobalMenuKind::View => vec![
            ("Mission Control (Áreas)", "F3", Message::ToggleOverview),
            ("Alternar Tela Cheia", "F11", Message::RunWmAction("fullscreen".to_string())),
            ("Maximizar Janela", "⌘M", Message::RunWmAction("maximize".to_string())),
        ],
        GlobalMenuKind::Window => {
            let mut v = vec![
                ("Minimizar Janela", "⌘H", minimize_msg(focused_id.as_deref().map(str::to_string))),
                ("Maximizar / Restaurar", "⌘M", Message::RunWmAction("maximize".to_string())),
                ("Encaixar à Esquerda", "⌘←", Message::RunWmAction("snap-left".to_string())),
                ("Encaixar à Direita", "⌘→", Message::RunWmAction("snap-right".to_string())),
            ];
            if let Some(id) = focused_id {
                v.push(("Fechar Janela", "⌘W", Message::CloseWindow(id.to_string())));
            }
            v
        }
        GlobalMenuKind::Help => vec![
            ("Arquitetura PenguinDE & Temas", "", Message::OpenSettings),
            ("Recarregar Configuração", "", Message::ReloadThemeAndConfig),
        ],
        _ => Vec::new(),
    };

    let mut col = column![].spacing(2).width(Length::Fill);
    for (idx, (label, shortcut, msg)) in items.into_iter().enumerate() {
        if kind == GlobalMenuKind::System && (idx == 2 || idx == 5) {
            col = col.push(container(divider()).padding([4, 6]));
        }

        let mut row_content = row![
            text(label)
                .size(12.5)
                .font(ui_font(tokens))
                .color(MAC_TEXT_PRIMARY),
            Space::new().width(Length::Fill),
        ]
        .align_y(Alignment::Center);

        if !shortcut.is_empty() {
            row_content = row_content.push(
                text(shortcut)
                    .size(11.0)
                    .font(ui_font(tokens))
                    .color(MAC_TEXT_MUTED),
            );
        }

        col = col.push(
            button(row_content)
                .width(Length::Fill)
                .padding([6, 10])
                .on_press(msg)
                .style(move |_, status| menu_item_button(tokens, status)),
        );
    }

    popover_panel(tokens, col)
        .padding(6)
        .width(Length::Fixed(256.0))
        .into()
}

fn calendar_popup<'a>(tokens: &'a ThemeTokens) -> Element<'a, Message> {
    let today = Local::now();
    let year = today.year();
    let month = today.month();
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_else(|| today.date_naive());
    let start_offset = first.weekday().num_days_from_sunday() as usize;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    };

    let header = column![
        text(today.format("%B %Y").to_string())
            .size(15.0)
            .font(bold_font(tokens))
            .color(MAC_TEXT_PRIMARY),
        text(today.format("Hoje, %d de %B").to_string())
            .size(11.5)
            .font(ui_font(tokens))
            .color(MAC_TEXT_MUTED),
    ]
    .spacing(2);

    let weekdays = row![
        day_lbl(tokens, "D"),
        day_lbl(tokens, "S"),
        day_lbl(tokens, "T"),
        day_lbl(tokens, "Q"),
        day_lbl(tokens, "Q"),
        day_lbl(tokens, "S"),
        day_lbl(tokens, "S"),
    ]
    .spacing(4);

    let mut cal = column![header, divider(), weekdays].spacing(8);
    let mut day = 1usize;

    for week in 0..6 {
        if day > days_in_month {
            break;
        }
        let mut r = row![].spacing(4);
        for col_idx in 0..7 {
            let cell_idx = week * 7 + col_idx;
            if cell_idx < start_offset || day > days_in_month {
                r = r.push(Space::new().width(34).height(28));
            } else {
                let is_today = day as u32 == today.day();
                let cell = container(
                    text(format!("{day}"))
                        .size(12.5)
                        .font(if is_today {
                            bold_font(tokens)
                        } else {
                            ui_font(tokens)
                        })
                        .color(if is_today {
                            MAC_BLACK
                        } else {
                            MAC_TEXT_PRIMARY
                        }),
                )
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(28.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: if is_today {
                        Some(Background::Color(MAC_TEXT_PRIMARY))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });
                r = r.push(cell);
                day += 1;
            }
        }
        cal = cal.push(r);
    }

    popover_panel(tokens, cal)
        .padding(14)
        .width(Length::Fixed(304.0))
        .into()
}

fn day_lbl<'a>(tokens: &'a ThemeTokens, d: &'a str) -> Element<'a, Message> {
    container(
        text(d)
            .size(11.0)
            .font(bold_font(tokens))
            .color(MAC_TEXT_MUTED),
    )
    .width(Length::Fixed(34.0))
    .align_x(Alignment::Center)
    .into()
}

fn stat_row<'a>(label: &'static str, value: String, tokens: &'a ThemeTokens) -> Element<'a, Message> {
    row![
        text(label)
            .size(11.5)
            .font(ui_font(tokens))
            .color(MAC_TEXT_MUTED),
        Space::new().width(Length::Fill),
        text(value)
            .size(11.5)
            .font(bold_font(tokens))
            .color(MAC_TEXT_PRIMARY),
    ]
    .align_y(Alignment::Center)
    .into()
}

fn volume_popup<'a>(tokens: &'a ThemeTokens, hw: &'a HardwareStatus) -> Element<'a, Message> {
    let vol_ic = crate::ui::volume_icon(hw);
    let vol_txt = if hw.muted {
        "Mudo".to_string()
    } else {
        format!("{}%", hw.volume_pct)
    };

    let body = column![
        row![
            icon(vol_ic, 15.0),
            text("Saída de Áudio")
                .size(13.5)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            pill_badge(tokens, vol_txt),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            secondary_button(tokens, "−", Message::StepVolume(-5)),
            slider(0..=150, hw.volume_pct.min(150), Message::SetVolume)
                .width(Length::Fill)
                .style(move |_, status| styled_slider(tokens, status)),
            secondary_button(tokens, "+", Message::StepVolume(5)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            secondary_button(tokens, "0%", Message::SetVolume(0)),
            secondary_button(tokens, "25%", Message::SetVolume(25)),
            secondary_button(tokens, "50%", Message::SetVolume(50)),
            secondary_button(tokens, "75%", Message::SetVolume(75)),
            secondary_button(tokens, "100%", Message::SetVolume(100)),
            Space::new().width(Length::Fill),
            accent_button(
                tokens,
                if hw.muted { "Ativar Som" } else { "Silenciar" },
                Message::ToggleMute,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(12);

    popover_panel(tokens, body)
        .padding(14)
        .width(Length::Fixed(330.0))
        .into()
}

fn brightness_popup<'a>(tokens: &'a ThemeTokens, hw: &'a HardwareStatus) -> Element<'a, Message> {
    let body = column![
        row![
            icon(icons::sun(), 15.0),
            text("Brilho da Tela")
                .size(13.5)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            pill_badge(tokens, format!("{}%", hw.brightness_pct)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            secondary_button(tokens, "−", Message::StepBrightness(-5)),
            slider(
                5..=100,
                hw.brightness_pct.clamp(5, 100),
                Message::SetBrightness,
            )
            .width(Length::Fill)
            .style(move |_, status| styled_slider(tokens, status)),
            secondary_button(tokens, "+", Message::StepBrightness(5)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            secondary_button(tokens, "25%", Message::SetBrightness(25)),
            secondary_button(tokens, "50%", Message::SetBrightness(50)),
            secondary_button(tokens, "75%", Message::SetBrightness(75)),
            secondary_button(tokens, "100%", Message::SetBrightness(100)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(12);

    popover_panel(tokens, body)
        .padding(14)
        .width(Length::Fixed(320.0))
        .into()
}

fn battery_popup<'a>(tokens: &'a ThemeTokens, hw: &'a HardwareStatus) -> Element<'a, Message> {
    let pct = hw.battery_pct.unwrap_or(100);
    let info = hw.battery_info.as_ref();

    let charging = hw.battery_charging;
    let (bat_ic, header_txt, badge_txt) = if charging {
        (
            icons::battery_charging_green(),
            "Bateria & Energia (Carregando)",
            format!("⚡ {pct}%"),
        )
    } else {
        (
            icons::battery(),
            "Bateria & Energia",
            format!("{pct}%"),
        )
    };

    let state_txt = info
        .map(|i| i.status.as_str())
        .unwrap_or(if charging {
            "Conectado à tomada — Carregando"
        } else {
            "Alimentado pela bateria"
        });

    let time_txt = info
        .and_then(|i| i.time_remaining.as_deref())
        .unwrap_or(if charging {
            "Conectado à fonte de energia"
        } else {
            "Calculando estimativa..."
        });

    // 1. Status Principal & Nível
    let main_status_card = glass_card(
        tokens,
        column![
            row![
                text(state_txt)
                    .size(13.0)
                    .font(bold_font(tokens))
                    .color(if charging { MAC_GREEN_NORMAL } else { MAC_TEXT_PRIMARY }),
                Space::new().width(Length::Fill),
                text(time_txt)
                    .size(11.5)
                    .font(ui_font(tokens))
                    .color(MAC_TEXT_MUTED),
            ]
            .align_y(Alignment::Center),
            progress_bar_f32(pct as f32),
        ]
        .spacing(8),
    );

    // 2. Telemetria e Saúde
    let mut telemetry_col = column![].spacing(6);
    if let Some(i) = info {
        if let Some(health) = i.health_pct {
            telemetry_col = telemetry_col.push(stat_row(
                "Saúde da Bateria",
                format!("{:.1}% (capacidade original)", health),
                tokens,
            ));
        }
        if let Some(cycles) = i.cycles {
            telemetry_col = telemetry_col.push(stat_row(
                "Ciclos de Carga",
                format!("{cycles} ciclos"),
                tokens,
            ));
        }
        if let Some(pw) = i.power_w {
            let label = if charging { "Taxa de Recarga" } else { "Consumo Atual" };
            telemetry_col = telemetry_col.push(stat_row(
                label,
                format!("{:.2} W", pw),
                tokens,
            ));
        }
        if let Some(v) = i.voltage_v {
            telemetry_col = telemetry_col.push(stat_row(
                "Tensão",
                format!("{:.2} V", v),
                tokens,
            ));
        }
        if let (Some(now_wh), Some(full_wh)) = (i.energy_now_wh, i.energy_full_wh) {
            let design_txt = i.energy_design_wh.map(|d| format!(" (Design: {:.1} Wh)", d)).unwrap_or_default();
            telemetry_col = telemetry_col.push(stat_row(
                "Capacidade de Energia",
                format!("{:.1} / {:.1} Wh{}", now_wh, full_wh, design_txt),
                tokens,
            ));
        }
        let ac_txt = if i.ac_online {
            "Conectado à tomada (Adaptador AC)"
        } else {
            "Desconectado (Bateria)"
        };
        telemetry_col = telemetry_col.push(stat_row("Fonte de Alimentação", ac_txt.to_string(), tokens));
        if let Some(ref mfr) = i.manufacturer {
            let model_txt = i.model.as_deref().unwrap_or("");
            telemetry_col = telemetry_col.push(stat_row("Fabricante & Modelo", format!("{mfr} {model_txt}").trim().to_string(), tokens));
        }
        if let Some(ref tech) = i.technology {
            telemetry_col = telemetry_col.push(stat_row("Tecnologia", tech.clone(), tokens));
        }
    } else {
        telemetry_col = telemetry_col.push(stat_row(
            "Fonte de Alimentação",
            if charging { "Carregando" } else { "Bateria" }.to_string(),
            tokens,
        ));
    }
    let telemetry_card = glass_card(tokens, telemetry_col);

    // 3. Perfil de Energia
    let profile_label = match hw.power_profile.as_str() {
        "performance" => "Desempenho",
        "power-saver" => "Economia de Energia",
        _ => "Balanceado",
    };
    let power_card = glass_card(
        tokens,
        row![
            column![
                text("Perfil de Energia")
                    .size(11.5)
                    .font(ui_font(tokens))
                    .color(MAC_TEXT_MUTED),
                text(profile_label)
                    .size(12.5)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            accent_button(tokens, "Alternar Perfil", Message::CyclePowerProfile),
        ]
        .align_y(Alignment::Center),
    );

    let body = column![
        row![
            icon(bat_ic, 16.0),
            text(header_txt)
                .size(13.5)
                .font(bold_font(tokens))
                .color(MAC_TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            pill_badge(tokens, badge_txt),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        main_status_card,
        telemetry_card,
        power_card,
    ]
    .spacing(10);

    popover_panel(tokens, body)
        .padding(14)
        .width(Length::Fixed(350.0))
        .into()
}

fn close_msg(id: Option<String>) -> Message {
    match id {
        Some(id) => Message::CloseWindow(id),
        None => Message::RunWmAction("close".to_string()),
    }
}

fn minimize_msg(id: Option<String>) -> Message {
    match id {
        Some(id) => Message::MinimizeWindow(id),
        None => Message::CloseOverlay,
    }
}

pub fn confirm_modal_overlay<'a>(
    tokens: &'a ThemeTokens,
    action: PowerAction,
    anim_progress: f32,
) -> Element<'a, Message> {
    use iced::widget::{mouse_area, stack};
    use penguimde_ui::components::confirm_modal;

    let p = anim_progress.clamp(0.0, 1.0);
    let sheet = confirm_modal(
        tokens,
        action.modal_title(),
        action.modal_description(),
        "Cancelar",
        Message::CloseOverlay,
        action.confirm_label(),
        Message::SystemPower(action.systemctl_arg()),
    )
    .width(Length::Fixed(420.0));

    let backdrop = mouse_area(
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.65 * p))),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseOverlay);

    let positioned = container(crate::ui::animated_popup(sheet, 0.5, 0.5, p))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    stack![backdrop, positioned].into()
}
