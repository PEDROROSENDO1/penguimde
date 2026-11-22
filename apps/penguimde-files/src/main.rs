#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use iced::widget::{Space, button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length, Task, Theme};
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::components::{
    divider, glass_card, pill_badge, secondary_button, sidebar_nav_button, sidebar_panel,
};
use penguimde_ui::fonts::{active_fonts, bold_font, ui_font};
use penguimde_ui::icons::{self, icon};
use penguimde_ui::theme::{
    MAC_TEXT_MUTED, MAC_TEXT_PRIMARY, MAC_TEXT_SECONDARY, card_surface, menu_item_button,
    styled_input, to_iced_theme, window_surface,
};
use rayon::prelude::*;
use std::fs;
use std::path::PathBuf;

const PAGE_CHUNK: usize = 150;

#[derive(Debug, Clone)]
struct FileEntry {
    name: String,
    name_lower: String,
    path: PathBuf,
    is_dir: bool,
    size_label: String,
}

#[derive(Debug, Clone)]
enum Message {
    Navigate(PathBuf),
    GoUp,
    ToggleHidden,
    FilterChanged(String),
    OpenEntry(PathBuf, bool),
    DirLoaded(PathBuf, Vec<FileEntry>),
    ShowMore,
}

struct FilesApp {
    tokens: ThemeTokens,
    cached_theme: Theme,
    cwd: PathBuf,
    places: Vec<(&'static str, PathBuf)>,
    entries: Vec<FileEntry>,
    filtered_indices: Vec<usize>,
    visible_limit: usize,
    show_hidden: bool,
    filter: String,
}

fn scan_dir_parallel(cwd: PathBuf, show_hidden: bool) -> (PathBuf, Vec<FileEntry>) {
    let Ok(rd) = fs::read_dir(&cwd) else {
        return (cwd, Vec::new());
    };
    let raw_entries: Vec<_> = rd.flatten().collect();
    let mut list: Vec<FileEntry> = raw_entries
        .into_par_iter()
        .filter_map(|entry| {
            let raw_name = entry.file_name();
            if !show_hidden && raw_name.as_encoded_bytes().starts_with(b".") {
                return None;
            }
            let name = raw_name.to_string_lossy().into_owned();
            let is_dir = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
            let size_label = if is_dir {
                "Pasta".to_string()
            } else {
                format_size(entry.metadata().map(|m| m.len()).unwrap_or(0))
            };
            Some(FileEntry {
                name_lower: name.to_lowercase(),
                name,
                path: entry.path(),
                is_dir,
                size_label,
            })
        })
        .collect();

    list.par_sort_unstable_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name_lower.cmp(&b.name_lower))
    });
    (cwd, list)
}

impl FilesApp {
    fn boot() -> (Self, Task<Message>) {
        let tokens = ThemeTokens::load();
        let cached_theme = to_iced_theme(&tokens);
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let places = vec![
            ("Início", home.clone()),
            ("Documentos", home.join("Documents")),
            ("Downloads", home.join("Downloads")),
            ("Projetos", home.join("Projects")),
            ("Raiz (/)", PathBuf::from("/")),
        ];
        let initial_cwd = home.clone();
        let app = Self {
            tokens,
            cached_theme,
            cwd: home,
            places,
            entries: Vec::new(),
            filtered_indices: Vec::new(),
            visible_limit: PAGE_CHUNK,
            show_hidden: false,
            filter: String::new(),
        };
        let task = Task::perform(
            async move { scan_dir_parallel(initial_cwd, false) },
            |(path, list)| Message::DirLoaded(path, list),
        );
        (app, task)
    }

    fn rebuild_filter(&mut self) {
        let filter_q = self.filter.trim().to_lowercase();
        if filter_q.is_empty() {
            self.filtered_indices = (0..self.entries.len()).collect();
        } else {
            self.filtered_indices = self
                .entries
                .iter()
                .enumerate()
                .filter_map(|(i, e)| e.name_lower.contains(&filter_q).then_some(i))
                .collect();
        }
        self.visible_limit = PAGE_CHUNK;
    }

    fn load_dir_task(&self) -> Task<Message> {
        let cwd = self.cwd.clone();
        let show_hidden = self.show_hidden;
        Task::perform(
            async move { scan_dir_parallel(cwd, show_hidden) },
            |(path, list)| Message::DirLoaded(path, list),
        )
    }

    fn navigate_to(&mut self, path: PathBuf) -> Task<Message> {
        self.cwd = path;
        self.filter.clear();
        self.load_dir_task()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(path) if path.is_dir() => self.navigate_to(path),
            Message::Navigate(_) => Task::none(),
            Message::GoUp => {
                if let Some(parent) = self.cwd.parent().map(PathBuf::from) {
                    return self.navigate_to(parent);
                }
                Task::none()
            }
            Message::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                self.load_dir_task()
            }
            Message::FilterChanged(q) => {
                self.filter = q;
                self.rebuild_filter();
                Task::none()
            }
            Message::OpenEntry(path, is_dir) => {
                if is_dir {
                    self.navigate_to(path)
                } else {
                    let arg = path.to_string_lossy().into_owned();
                    penguimde_core::spawn_detached("xdg-open", &[&arg]);
                    Task::none()
                }
            }
            Message::DirLoaded(path, list) => {
                if path == self.cwd {
                    self.entries = list;
                    self.rebuild_filter();
                }
                Task::none()
            }
            Message::ShowMore => {
                self.visible_limit = self.visible_limit.saturating_add(PAGE_CHUNK);
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let tokens = &self.tokens;

        let mut sidebar_col = column![
            row![
                icon(icons::folder(), 17.0),
                text("Arquivos")
                    .size(15.5)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            divider(),
        ]
        .spacing(6)
        .width(Length::Fixed(185.0));

        for (label, target) in &self.places {
            let active = &self.cwd == target;
            let txt = if active {
                MAC_TEXT_PRIMARY
            } else {
                MAC_TEXT_SECONDARY
            };
            sidebar_col = sidebar_col.push(
                sidebar_nav_button(
                    row![
                        icon(icons::folder(), 14.0),
                        text(*label)
                            .size(12.5)
                            .font(if active {
                                bold_font(tokens)
                            } else {
                                ui_font(tokens)
                            })
                            .color(txt),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    active,
                    Message::Navigate(target.clone()),
                )
                .padding([7, 10]),
            );
        }

        let sidebar = sidebar_panel(tokens, sidebar_col);

        // Top toolbar
        let total_visible = self.filtered_indices.len();
        let shown_count = total_visible.min(self.visible_limit);

        let toolbar = row![
            secondary_button(tokens, "↑ Subir", Message::GoUp),
            container(
                text(self.cwd.display().to_string())
                    .size(12.5)
                    .font(bold_font(tokens))
                    .color(MAC_TEXT_PRIMARY),
            )
            .padding([7, 12])
            .width(Length::Fill)
            .style(move |_| card_surface(tokens)),
            text_input("Filtrar pasta...", &self.filter)
                .font(ui_font(tokens))
                .on_input(Message::FilterChanged)
                .padding([7, 12])
                .width(Length::Fixed(180.0))
                .style(move |_, status| styled_input(tokens, status)),
            secondary_button(
                tokens,
                if self.show_hidden {
                    "Ocultos: Sim"
                } else {
                    "Ocultos: Não"
                },
                Message::ToggleHidden,
            ),
            pill_badge(tokens, format!("{total_visible} itens")),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut list_col = column![].spacing(3).width(Length::Fill);
        if total_visible == 0 {
            list_col = list_col.push(
                container(
                    text("Pasta vazia ou nenhum arquivo corresponde ao filtro.")
                        .size(13.0)
                        .font(ui_font(tokens))
                        .color(MAC_TEXT_MUTED),
                )
                .padding(24),
            );
        } else {
            for &idx in &self.filtered_indices[..shown_count] {
                let item = &self.entries[idx];
                let ic = if item.is_dir {
                    icons::folder()
                } else {
                    icons::file_text()
                };

                let row_btn = button(
                    row![
                        icon(ic, 15.5),
                        text(&item.name)
                            .size(13.0)
                            .font(if item.is_dir {
                                bold_font(tokens)
                            } else {
                                ui_font(tokens)
                            })
                            .color(if item.is_dir {
                                MAC_TEXT_PRIMARY
                            } else {
                                MAC_TEXT_SECONDARY
                            }),
                        Space::new().width(Length::Fill),
                        text(&item.size_label)
                            .size(11.5)
                            .font(ui_font(tokens))
                            .color(MAC_TEXT_MUTED),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([8, 12])
                .width(Length::Fill)
                .on_press(Message::OpenEntry(item.path.clone(), item.is_dir))
                .style(move |_, status| menu_item_button(tokens, status));
                list_col = list_col.push(row_btn);
            }
            if shown_count < total_visible {
                let remaining = total_visible - shown_count;
                list_col = list_col.push(
                    container(secondary_button(
                        tokens,
                        format!("Carregar mais ({remaining} restantes)"),
                        Message::ShowMore,
                    ))
                    .padding([8, 12]),
                );
            }
        }

        let main_card = glass_card(
            tokens,
            column![
                toolbar,
                divider(),
                scrollable(list_col)
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .spacing(10)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        container(
            row![sidebar, main_card]
                .spacing(14)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| window_surface(tokens))
        .into()
    }

    fn theme(&self) -> Theme {
        self.cached_theme.clone()
    }
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn main() -> iced::Result {
    penguimde_ui::configure_vulkan_only();
    let initial_tokens = ThemeTokens::load();
    let mut app = iced::application(FilesApp::boot, FilesApp::update, FilesApp::view)
        .title("PenguinDE Files")
        .theme(FilesApp::theme)
        .default_font(ui_font(&initial_tokens));
    for &font in active_fonts(&initial_tokens) {
        app = app.font(font);
    }
    app.run()
}
