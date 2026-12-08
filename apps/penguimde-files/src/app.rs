use crate::ops::clipboard::Clipboard;
use crate::ops::file_ops::{self, ConflictPolicy, FileDetails, FileEntry, MountEntry, PasteReport};
use crate::ui;
use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced::{Element, Point, Size, Task, Theme};
use penguimde_ui::animation::Tween;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const RENAME_INPUT: &str = "penguimde-files-rename";
pub const CREATE_INPUT: &str = "penguimde-files-create";
pub const PATH_INPUT: &str = "penguimde-files-path";
pub const SEARCH_INPUT: &str = "penguimde-files-search";
pub const OPEN_WITH_INPUT: &str = "penguimde-files-open-with";
pub const TOAST_LIFETIME: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    List,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowControl {
    Minimize,
    Maximize,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Size,
    Modified,
    Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateKind {
    Folder,
    File,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub kind: ui::theme::ToastKind,
    pub created: Instant,
    pub anim: Tween,
    pub closing: bool,
}

#[derive(Debug, Clone)]
pub struct ContextMenuState {
    pub x: f32,
    pub y: f32,
    pub target: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub enum Modal {
    Rename {
        path: PathBuf,
        is_dir: bool,
        stem: String,
        extension: Option<String>,
        error: Option<String>,
    },
    Create {
        kind: CreateKind,
        value: String,
        error: Option<String>,
    },
    Delete {
        paths: Vec<PathBuf>,
        permanent: bool,
    },
    Conflicts {
        sources: Vec<PathBuf>,
        destination: PathBuf,
        cut: bool,
        conflicts: Vec<PathBuf>,
    },
    Properties {
        path: PathBuf,
        details: Option<Result<FileDetails, String>>,
    },
    OpenWith {
        path: PathBuf,
        value: String,
        error: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub enum ContextAction {
    Open,
    ExecuteAppImage,
    OpenWith,
    Cut,
    Copy,
    Paste,
    Rename,
    Trash,
    DeletePermanently,
    CopyPath,
    OpenTerminal,
    Properties,
    Pin,
    NewFolder,
    NewFile,
    Refresh,
    SelectAll,
}

// Several variants carry the results of `Task::perform` futures (and are also
// useful for future commands); the dead-code lint cannot see through function
// items passed to `Task::perform`.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum Message {
    Event(iced::Event),
    WindowOpened(iced::window::Id),
    WindowId(Option<iced::window::Id>),
    DragWindow,
    ResizeWindow(iced::window::Direction),
    MinimizeWindow,
    ToggleMaximize,
    CloseWindow,
    MaximizedChanged(bool),
    WindowControlHover(Option<WindowControl>),
    StartSearch,
    SearchEditing(bool),
    ToggleHeaderMenu,
    CloseHeaderMenu,
    CursorMoved(Point),
    DismissOverlays,
    DirLoaded {
        path: PathBuf,
        result: Result<Vec<FileEntry>, String>,
    },
    DirSizesLoaded {
        path: PathBuf,
        sizes: Vec<(PathBuf, u64)>,
    },
    Navigate(PathBuf),
    NavigateRaw(String),
    Back,
    Forward,
    Up,
    Refresh,
    FilterChanged(String),
    ClearFilter,
    ToggleHidden,
    SetViewMode(ViewMode),
    SortBy(SortKey),
    RowClicked(usize),
    RowDoubleClicked(PathBuf, bool),
    RowRightClicked(usize),
    BackgroundRightClicked,
    CloseContext,
    ContextAction(ContextAction),
    MoveFocus(FocusStep),
    SelectAll,
    ClearSelection,
    OpenFocused,
    CopySelection,
    CutSelection,
    Paste,
    PasteWith(ConflictPolicy),
    StartRename,
    RenameChanged(String),
    SubmitRename,
    StartCreate(CreateKind),
    CreateChanged(String),
    SubmitCreate,
    RequestDelete {
        permanent: bool,
    },
    ConfirmPermanentDelete,
    TrashSelection,
    StartProperties(PathBuf),
    PropertiesLoaded(Result<FileDetails, String>),
    StartOpenWith(PathBuf),
    OpenWithChanged(String),
    SubmitOpenWith,
    OpenTerminal(Option<PathBuf>),
    TerminalFinished(Result<(), String>),
    OpenPath(PathBuf),
    ExecuteAppImage(PathBuf),
    ExecuteFinished(Result<(), String>),
    OpenFinished(Result<(), String>),
    CopyPath(PathBuf),
    OperationFinished {
        label: String,
        refresh: bool,
        result: Result<(), String>,
    },
    PasteFinished(Result<PasteReport, String>),
    CancelModal,
    Toast(String),
    ToastWarning(String),
    ToastError(String),
    ToastSuccess(String),
    DismissToast,
    AnimationTick,
    ToastTick,
    Tick,
    PathEditing(bool),
    PathInputChanged(String),
    SubmitPath,
    PinCurrent,
    Unpin(PathBuf),
    Noop,
}

#[derive(Debug, Clone, Copy)]
pub enum FocusStep {
    Previous,
    Next,
    PageUp,
    PageDown,
    GridLeft,
    GridRight,
}

pub struct FilesApp {
    pub cwd: PathBuf,
    pub entries: Vec<FileEntry>,
    pub visible: Vec<usize>,
    pub filter: String,
    pub show_hidden: bool,
    pub view_mode: ViewMode,
    pub sort: SortKey,
    pub sort_ascending: bool,
    pub selection: HashSet<PathBuf>,
    pub focused: Option<PathBuf>,
    pub anchor: Option<PathBuf>,
    last_click: Option<(PathBuf, Instant)>,
    pub clipboard: Clipboard,
    pub pending_cut: bool,
    pub modal: Option<Modal>,
    pub context_menu: Option<ContextMenuState>,
    pub toast: Option<Toast>,
    pub overlay_anim: Tween,
    pub content_anim: Tween,
    last_anim: Instant,
    pub loading: bool,
    pub cursor: Point,
    pub window_size: Size,
    pub window_id: Option<iced::window::Id>,
    pub maximized: bool,
    pub modifiers: Modifiers,
    pub pins: Vec<PathBuf>,
    pub mounts: Vec<MountEntry>,
    pub free_space: Option<u64>,
    pub status_note: Option<String>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    pub path_editing: bool,
    pub path_input: String,
    pub search_editing: bool,
    pub header_menu: bool,
    pub hovered_window_control: Option<WindowControl>,
    pub window_focused: bool,
    dir_mtime: Option<std::time::SystemTime>,
}

impl FilesApp {
    pub fn boot() -> (Self, Task<Message>) {
        let home = file_ops::home_dir();
        let initial = std::env::args()
            .nth(1)
            .map(PathBuf::from)
            .filter(|path| path.is_dir())
            .unwrap_or(home);
        let pins = load_pins();
        let mounts = file_ops::mounted_drives();
        let free_space = file_ops::free_space(&initial);
        let dir_mtime = dir_mtime_of(&initial);
        let app = Self {
            cwd: initial.clone(),
            entries: Vec::new(),
            visible: Vec::new(),
            filter: String::new(),
            show_hidden: false,
            view_mode: ViewMode::List,
            sort: SortKey::Name,
            sort_ascending: true,
            selection: HashSet::new(),
            focused: None,
            anchor: None,
            last_click: None,
            clipboard: Clipboard::Empty,
            pending_cut: false,
            modal: None,
            context_menu: None,
            toast: None,
            overlay_anim: Tween::new(0.22, 0.15),
            content_anim: Tween::new(0.20, 0.12),
            last_anim: Instant::now(),
            loading: true,
            cursor: Point::new(0.0, 0.0),
            window_size: Size::new(1180.0, 760.0),
            window_id: None,
            maximized: false,
            modifiers: Modifiers::NONE,
            pins,
            mounts,
            free_space,
            status_note: None,
            back: Vec::new(),
            forward: Vec::new(),
            path_editing: false,
            path_input: String::new(),
            search_editing: false,
            header_menu: false,
            hovered_window_control: None,
            window_focused: true,
            dir_mtime,
        };
        let task = Task::batch([
            app.load_dir(initial),
            iced::window::latest().map(Message::WindowId),
        ]);
        (app, task)
    }

    pub fn theme(&self) -> Theme {
        ui::theme::app_theme()
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        let mut subscriptions = vec![
            iced::event::listen().map(Message::Event),
            iced::window::open_events().map(Message::WindowOpened),
            iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
        ];
        // High-rate ticks only while something is actually moving, so the file
        // manager stays idle (0 fps redraw) once the animations settle.
        if self.overlay_anim.is_active()
            || self.content_anim.is_active()
            || self
                .toast
                .as_ref()
                .is_some_and(|toast| toast.anim.is_active())
        {
            subscriptions
                .push(iced::time::every(Duration::from_millis(16)).map(|_| Message::AnimationTick));
        }
        // Low-rate ticks keep the toast lifetime/progress bar accurate without
        // paying for a 60 fps redraw during the five seconds it is visible.
        if self.toast.is_some() {
            subscriptions
                .push(iced::time::every(Duration::from_millis(100)).map(|_| Message::ToastTick));
        }
        iced::Subscription::batch(subscriptions)
    }

    // -----------------------------------------------------------------------
    // Directory loading / navigation
    // -----------------------------------------------------------------------

    fn load_dir(&self, path: PathBuf) -> Task<Message> {
        let show_hidden = self.show_hidden;
        Task::perform(
            async move {
                let scan_path = path.clone();
                let result =
                    file_ops::run_blocking(move || file_ops::scan_dir(&scan_path, show_hidden))
                        .await;
                (path, result)
            },
            |(path, result)| Message::DirLoaded { path, result },
        )
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    fn navigate_to(&mut self, path: PathBuf) -> Task<Message> {
        if path == file_ops::trash_dir() {
            let _ = std::fs::create_dir_all(&path);
        }
        let path = normalize_path(&path);
        if path == self.cwd {
            return self.load_dir(path);
        }
        self.back.push(self.cwd.clone());
        self.forward.clear();
        self.cwd = path.clone();
        self.filter.clear();
        self.selection.clear();
        self.focused = None;
        self.anchor = None;
        self.last_click = None;
        self.context_menu = None;
        self.path_editing = false;
        self.search_editing = false;
        self.header_menu = false;
        self.loading = true;
        self.load_dir(path)
    }

    fn go_back(&mut self) -> Task<Message> {
        let Some(target) = self.back.pop() else {
            return Task::none();
        };
        if target.is_dir() {
            self.forward.push(self.cwd.clone());
            self.cwd = target.clone();
            self.filter.clear();
            self.search_editing = false;
            self.header_menu = false;
            self.selection.clear();
            self.focused = None;
            self.anchor = None;
            self.loading = true;
            self.load_dir(target)
        } else {
            self.toast_error(format!("“{}” is no longer available.", target.display()));
            Task::none()
        }
    }

    fn go_forward(&mut self) -> Task<Message> {
        let Some(target) = self.forward.pop() else {
            return Task::none();
        };
        if target.is_dir() {
            self.back.push(self.cwd.clone());
            self.cwd = target.clone();
            self.filter.clear();
            self.search_editing = false;
            self.header_menu = false;
            self.selection.clear();
            self.focused = None;
            self.anchor = None;
            self.loading = true;
            self.load_dir(target)
        } else {
            self.toast_error(format!("“{}” is no longer available.", target.display()));
            Task::none()
        }
    }

    fn go_up(&mut self) -> Task<Message> {
        let Some(parent) = self.cwd.parent().map(Path::to_path_buf) else {
            return Task::none();
        };
        self.navigate_to(parent)
    }

    fn refresh(&self) -> Task<Message> {
        self.load_dir(self.cwd.clone())
    }

    fn rebuild_visible(&mut self) {
        let query = self.filter.trim().to_lowercase();
        let mut visible: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| query.is_empty() || entry.name.to_lowercase().contains(&query))
            .map(|(index, _)| index)
            .collect();

        let asc = self.sort_ascending;
        visible.sort_by(|&a, &b| {
            let a = &self.entries[a];
            let b = &self.entries[b];
            if a.is_dir != b.is_dir {
                return b.is_dir.cmp(&a.is_dir);
            }
            let ordering = match self.sort {
                SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortKey::Size => a.size.cmp(&b.size),
                SortKey::Modified => a.modified.cmp(&b.modified),
                SortKey::Kind => a.kind_label.cmp(&b.kind_label),
            };
            if asc { ordering } else { ordering.reverse() }
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        self.visible = visible;
    }

    fn apply_dir_loaded(
        &mut self,
        path: PathBuf,
        result: Result<Vec<FileEntry>, String>,
    ) -> Task<Message> {
        if path != self.cwd {
            return Task::none();
        }
        self.loading = false;
        self.restart_content_anim();
        match result {
            Ok(entries) => {
                self.entries = entries;
                let paths: HashSet<&PathBuf> =
                    self.entries.iter().map(|entry| &entry.path).collect();
                self.selection.retain(|path| paths.contains(path));
                if self
                    .focused
                    .as_ref()
                    .is_some_and(|path| !paths.contains(path))
                {
                    self.focused = None;
                }
                if self
                    .anchor
                    .as_ref()
                    .is_some_and(|path| !paths.contains(path))
                {
                    self.anchor = None;
                }
                self.rebuild_visible();
                self.free_space = file_ops::free_space(&self.cwd);
                self.mounts = file_ops::mounted_drives();
                self.dir_mtime = dir_mtime_of(&self.cwd);
                self.load_dir_sizes()
            }
            Err(err) => {
                self.entries.clear();
                self.visible.clear();
                self.selection.clear();
                self.status_note = Some(err.clone());
                self.toast_error(err);
                Task::none()
            }
        }
    }

    fn load_dir_sizes(&self) -> Task<Message> {
        let dirs: Vec<PathBuf> = self
            .entries
            .iter()
            .filter(|entry| entry.is_dir)
            .map(|entry| entry.path.clone())
            .collect();
        if dirs.is_empty() {
            return Task::none();
        }
        let path = self.cwd.clone();
        Task::perform(
            async move {
                file_ops::run_blocking(move || {
                    let sizes = dirs
                        .into_iter()
                        .map(|dir| {
                            let size = file_ops::directory_size(&dir);
                            (dir, size)
                        })
                        .collect();
                    Ok(sizes)
                })
                .await
            },
            move |sizes| Message::DirSizesLoaded {
                path: path.clone(),
                sizes: sizes.unwrap_or_default(),
            },
        )
    }

    // -----------------------------------------------------------------------
    // Selection / focus
    // -----------------------------------------------------------------------

    pub fn entry_at_visible(&self, index: usize) -> Option<&FileEntry> {
        self.visible
            .get(index)
            .and_then(|&entry_index| self.entries.get(entry_index))
    }

    pub fn visible_entries(&self) -> impl Iterator<Item = &FileEntry> {
        self.visible
            .iter()
            .filter_map(|&index| self.entries.get(index))
    }

    fn clicked(&mut self, index: usize) {
        let Some(entry) = self.entry_at_visible(index).cloned() else {
            return;
        };
        let control = self.modifiers.control();
        let shift = self.modifiers.shift();

        if control {
            if self.selection.contains(&entry.path) {
                self.selection.remove(&entry.path);
            } else {
                self.selection.insert(entry.path.clone());
            }
            self.focused = Some(entry.path.clone());
            self.anchor = Some(entry.path);
        } else if shift {
            let anchor = self
                .anchor
                .clone()
                .or_else(|| self.focused.clone())
                .or_else(|| self.entry_at_visible(0).map(|item| item.path.clone()));
            if let Some(anchor) = anchor
                && let Some(anchor_index) = self.visible_path_index(&anchor)
                && let Some(current_index) = self.visible_path_index(&entry.path)
            {
                let (start, end) = if anchor_index <= current_index {
                    (anchor_index, current_index)
                } else {
                    (current_index, anchor_index)
                };
                self.selection.clear();
                for position in start..=end {
                    if let Some(item) = self.entry_at_visible(position) {
                        self.selection.insert(item.path.clone());
                    }
                }
                self.focused = Some(entry.path);
                self.anchor = Some(anchor);
            }
        } else {
            self.selection.clear();
            self.selection.insert(entry.path.clone());
            self.focused = Some(entry.path.clone());
            self.anchor = Some(entry.path);
        }
        self.context_menu = None;
    }

    fn visible_path_index(&self, path: &Path) -> Option<usize> {
        self.visible
            .iter()
            .position(|&index| self.entries[index].path == path)
    }

    fn focused_index(&self) -> Option<usize> {
        self.focused
            .as_deref()
            .and_then(|path| self.visible_path_index(path))
            .or_else(|| (!self.visible.is_empty()).then_some(0))
    }

    fn move_focus(&mut self, step: FocusStep) {
        if self.visible.is_empty() {
            return;
        }
        let current = self.focused_index().unwrap_or(0);
        let columns = self.grid_columns().max(1);
        let target = match step {
            FocusStep::Previous => current.saturating_sub(1),
            FocusStep::Next => (current + 1).min(self.visible.len() - 1),
            FocusStep::PageUp => current.saturating_sub(12),
            FocusStep::PageDown => (current + 12).min(self.visible.len() - 1),
            FocusStep::GridLeft => current.saturating_sub(columns),
            FocusStep::GridRight => (current + columns).min(self.visible.len() - 1),
        };
        let Some(entry) = self.entry_at_visible(target).cloned() else {
            return;
        };
        if self.modifiers.shift() {
            if self.anchor.is_none() {
                self.anchor = self.focused.clone().or_else(|| Some(entry.path.clone()));
            }
            if let Some(anchor) = self.anchor.clone()
                && let (Some(start), Some(end)) = (
                    self.visible_path_index(&anchor),
                    self.visible_path_index(&entry.path),
                )
            {
                let (start, end) = if start <= end {
                    (start, end)
                } else {
                    (end, start)
                };
                self.selection.clear();
                for position in start..=end {
                    if let Some(item) = self.entry_at_visible(position) {
                        self.selection.insert(item.path.clone());
                    }
                }
            }
        } else {
            self.selection.clear();
            self.selection.insert(entry.path.clone());
            self.anchor = Some(entry.path.clone());
        }
        self.focused = Some(entry.path);
    }

    fn select_all(&mut self) {
        self.selection = self
            .visible_entries()
            .map(|entry| entry.path.clone())
            .collect();
        if self.focused.is_none() {
            let first = self.entry_at_visible(0).map(|entry| entry.path.clone());
            if let Some(path) = first {
                self.focused = Some(path.clone());
                self.anchor = Some(path);
            }
        }
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = self.selection.iter().cloned().collect();
        if paths.is_empty()
            && let Some(path) = self.focused.clone()
        {
            paths.push(path);
        }
        paths.sort();
        paths
    }

    fn copy_selection(&mut self) -> Task<Message> {
        let paths = self.selected_paths();
        if paths.is_empty() {
            self.toast_warning("Select a file or folder first.");
            return Task::none();
        }
        let count = paths.len();
        self.clipboard = Clipboard::copy(paths);
        self.toast_info(format!("Copied {count} item(s)."));
        Task::none()
    }

    fn cut_selection(&mut self) -> Task<Message> {
        let paths = self.selected_paths();
        if paths.is_empty() {
            self.toast_warning("Select a file or folder first.");
            return Task::none();
        }
        let count = paths.len();
        self.clipboard = Clipboard::cut(paths);
        self.toast_info(format!("Cut {count} item(s) — paste to move."));
        Task::none()
    }

    // -----------------------------------------------------------------------
    // Clipboard / file operations
    // -----------------------------------------------------------------------

    fn start_paste(&mut self) -> Task<Message> {
        if self.clipboard.is_empty() {
            self.toast_warning("The clipboard is empty.");
            return Task::none();
        }
        let sources = self.clipboard.paths().to_vec();
        let destination = self.cwd.clone();
        let cut = matches!(&self.clipboard, Clipboard::Cut(_));
        let conflicts = file_ops::conflicts(&sources, &destination);
        if conflicts.is_empty() {
            self.spawn_paste(sources, destination, cut, ConflictPolicy::Overwrite)
        } else {
            self.modal = Some(Modal::Conflicts {
                sources,
                destination,
                cut,
                conflicts,
            });
            Task::none()
        }
    }

    fn spawn_paste(
        &mut self,
        sources: Vec<PathBuf>,
        destination: PathBuf,
        cut: bool,
        policy: ConflictPolicy,
    ) -> Task<Message> {
        self.modal = None;
        self.pending_cut = cut;
        Task::perform(
            async move {
                file_ops::run_blocking(move || file_ops::paste(&sources, &destination, cut, policy))
                    .await
            },
            Message::PasteFinished,
        )
    }

    fn trash_selection(&mut self) -> Task<Message> {
        let paths = self.selected_paths();
        if paths.is_empty() {
            self.toast_warning("Select something to move to Trash.");
            return Task::none();
        }
        let count = paths.len();
        self.selection.clear();
        Task::perform(
            async move { file_ops::run_blocking(move || file_ops::trash_paths(&paths)).await },
            move |result| Message::OperationFinished {
                label: format!("Moved {count} item(s) to Trash"),
                refresh: true,
                result,
            },
        )
    }

    fn request_delete(&mut self, permanent: bool) -> Task<Message> {
        let paths = self.selected_paths();
        if paths.is_empty() {
            self.toast_warning("Select something to delete.");
            return Task::none();
        }
        if permanent {
            self.modal = Some(Modal::Delete {
                paths,
                permanent: true,
            });
            Task::none()
        } else {
            self.trash_selection()
        }
    }

    fn confirm_permanent_delete(&mut self) -> Task<Message> {
        let Some(Modal::Delete {
            paths,
            permanent: true,
        }) = self.modal.clone()
        else {
            return Task::none();
        };
        let count = paths.len();
        self.modal = None;
        self.selection.clear();
        Task::perform(
            async move { file_ops::run_blocking(move || file_ops::delete_paths(&paths)).await },
            move |result| Message::OperationFinished {
                label: format!("Permanently deleted {count} item(s)"),
                refresh: true,
                result,
            },
        )
    }

    fn start_rename(&mut self) -> Task<Message> {
        let Some(path) = self.selected_paths().into_iter().next() else {
            self.toast_warning("Select one item to rename.");
            return Task::none();
        };
        if !path.exists() {
            self.toast_error("That item no longer exists.");
            return Task::none();
        }
        let is_dir = path.is_dir();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (stem, extension) = split_stem_extension(&name, is_dir);
        self.modal = Some(Modal::Rename {
            path,
            is_dir,
            stem,
            extension,
            error: None,
        });
        iced::widget::operation::focus(RENAME_INPUT)
    }

    fn submit_rename(&mut self) -> Task<Message> {
        let Some(Modal::Rename {
            path,
            is_dir,
            stem,
            extension,
            ..
        }) = self.modal.clone()
        else {
            return Task::none();
        };
        let stem = stem.trim();
        if stem.is_empty() {
            if let Some(Modal::Rename { error, .. }) = &mut self.modal {
                *error = Some("The name cannot be empty.".to_string());
            }
            return Task::none();
        }
        let mut name = stem.to_string();
        if !is_dir
            && let Some(ext) = extension
            && !ext.is_empty()
        {
            name.push('.');
            name.push_str(&ext);
        }
        if name
            == path
                .file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default()
        {
            self.modal = None;
            return Task::none();
        }
        self.modal = None;
        let label = format!("Renamed to “{name}”");
        Task::perform(
            async move {
                file_ops::run_blocking(move || file_ops::rename(&path, &name))
                    .await
                    .map(|_| ())
            },
            move |result| Message::OperationFinished {
                label,
                refresh: true,
                result,
            },
        )
    }

    fn start_create(&mut self, kind: CreateKind) -> Task<Message> {
        let value = match kind {
            CreateKind::Folder => "untitled folder".to_string(),
            CreateKind::File => "untitled.txt".to_string(),
        };
        self.modal = Some(Modal::Create {
            kind,
            value,
            error: None,
        });
        iced::widget::operation::focus(CREATE_INPUT)
    }

    fn submit_create(&mut self) -> Task<Message> {
        let Some(Modal::Create { kind, value, .. }) = self.modal.clone() else {
            return Task::none();
        };
        let name = value.trim().to_string();
        if name.is_empty() {
            if let Some(Modal::Create { error, .. }) = &mut self.modal {
                *error = Some("The name cannot be empty.".to_string());
            }
            return Task::none();
        }
        let parent = self.cwd.clone();
        let label = match kind {
            CreateKind::Folder => format!("Created folder “{name}”"),
            CreateKind::File => format!("Created file “{name}”"),
        };
        self.modal = None;
        Task::perform(
            async move {
                file_ops::run_blocking(move || {
                    match kind {
                        CreateKind::Folder => file_ops::create_folder(&parent, &name),
                        CreateKind::File => file_ops::create_file(&parent, &name),
                    }
                    .map(|_| ())
                })
                .await
            },
            move |result| Message::OperationFinished {
                label,
                refresh: true,
                result,
            },
        )
    }

    fn start_properties(&mut self, path: PathBuf) -> Task<Message> {
        self.context_menu = None;
        self.modal = Some(Modal::Properties {
            path: path.clone(),
            details: None,
        });
        Task::perform(
            async move { file_ops::run_blocking(move || file_ops::file_details(&path)).await },
            Message::PropertiesLoaded,
        )
    }

    fn start_open_with(&mut self, path: PathBuf) -> Task<Message> {
        self.modal = Some(Modal::OpenWith {
            path,
            value: String::new(),
            error: None,
        });
        iced::widget::operation::focus(OPEN_WITH_INPUT)
    }

    fn submit_open_with(&mut self) -> Task<Message> {
        let Some(Modal::OpenWith { path, value, .. }) = self.modal.clone() else {
            return Task::none();
        };
        if value.trim().is_empty() {
            if let Some(Modal::OpenWith { error, .. }) = &mut self.modal {
                *error = Some("Enter an application name.".to_string());
            }
            return Task::none();
        }
        self.modal = None;
        Task::perform(
            async move { file_ops::open_with(&path, &value) },
            Message::OpenFinished,
        )
    }

    fn open_terminal_task(&mut self, path: Option<PathBuf>) -> Task<Message> {
        let target = path
            .filter(|path| path.is_dir())
            .unwrap_or_else(|| self.cwd.clone());
        self.context_menu = None;
        Task::perform(
            async move { file_ops::open_terminal(&target) },
            Message::TerminalFinished,
        )
    }

    fn open_entry(&mut self, path: PathBuf, is_dir: bool) -> Task<Message> {
        if is_dir {
            self.navigate_to(path)
        } else if file_ops::is_appimage(&path) {
            // AppImages need the executable bit before they can run; granting
            // it on double-click is what users expect from a file manager.
            self.execute_appimage(path)
        } else {
            Task::perform(
                async move { file_ops::open_path(&path) },
                Message::OpenFinished,
            )
        }
    }

    fn execute_appimage(&mut self, path: PathBuf) -> Task<Message> {
        self.context_menu = None;
        Task::perform(
            async move { file_ops::execute_appimage(&path) },
            Message::ExecuteFinished,
        )
    }

    fn open_focused(&mut self) -> Task<Message> {
        let Some(path) = self.focused.clone() else {
            return Task::none();
        };
        let is_dir = path.is_dir();
        self.open_entry(path, is_dir)
    }

    fn open_selection_or_target(&mut self, target: Option<PathBuf>) -> Task<Message> {
        let paths = if self.selection.is_empty() {
            target.into_iter().collect::<Vec<_>>()
        } else {
            self.selected_paths()
        };
        if paths.is_empty() {
            return Task::none();
        }
        if paths.len() == 1 {
            let path = paths.into_iter().next().unwrap();
            let is_dir = path.is_dir();
            return self.open_entry(path, is_dir);
        }
        let mut tasks = Vec::new();
        for path in paths {
            if path.is_dir() {
                return self.navigate_to(path);
            }
            tasks.push(Task::perform(
                async move { file_ops::open_path(&path) },
                Message::OpenFinished,
            ));
        }
        Task::batch(tasks)
    }

    fn copy_path_to_clipboard(&mut self, path: PathBuf) -> Task<Message> {
        let text = path.display().to_string();
        self.toast_info("Path copied to clipboard.");
        iced::clipboard::write(text)
    }

    // -----------------------------------------------------------------------
    // Context menu
    // -----------------------------------------------------------------------

    fn open_context_for_row(&mut self, index: usize) {
        let Some(entry) = self.entry_at_visible(index).cloned() else {
            return;
        };
        if !self.selection.contains(&entry.path) {
            self.selection.clear();
            self.selection.insert(entry.path.clone());
            self.focused = Some(entry.path.clone());
            self.anchor = Some(entry.path.clone());
        }
        self.header_menu = false;
        self.position_context_menu(Some(entry.path));
    }

    fn position_context_menu(&mut self, target: Option<PathBuf>) {
        let max_x = (self.window_size.width - 270.0).max(12.0);
        let max_y = (self.window_size.height - 410.0).max(12.0);
        self.context_menu = Some(ContextMenuState {
            x: self.cursor.x.min(max_x).max(8.0),
            y: self.cursor.y.min(max_y).max(8.0),
            target,
        });
    }

    fn run_context_action(&mut self, action: ContextAction) -> Task<Message> {
        let target = self
            .context_menu
            .as_ref()
            .and_then(|menu| menu.target.clone());
        self.context_menu = None;
        match action {
            ContextAction::Open => self.open_selection_or_target(target),
            ContextAction::ExecuteAppImage => {
                let path = target.or_else(|| self.selected_paths().into_iter().next());
                match path {
                    Some(path) => self.execute_appimage(path),
                    None => Task::none(),
                }
            }
            ContextAction::OpenWith => {
                if let Some(path) = target.or_else(|| self.selected_paths().into_iter().next()) {
                    self.start_open_with(path)
                } else {
                    Task::none()
                }
            }
            ContextAction::Cut => self.cut_selection(),
            ContextAction::Copy => self.copy_selection(),
            ContextAction::Paste => self.start_paste(),
            ContextAction::Rename => self.start_rename(),
            ContextAction::Trash => self.trash_selection(),
            ContextAction::DeletePermanently => self.request_delete(true),
            ContextAction::CopyPath => {
                if let Some(path) = target.or_else(|| self.selected_paths().into_iter().next()) {
                    self.copy_path_to_clipboard(path)
                } else {
                    Task::none()
                }
            }
            ContextAction::OpenTerminal => self.open_terminal_task(target),
            ContextAction::Properties => {
                if let Some(path) = target.or_else(|| self.selected_paths().into_iter().next()) {
                    self.start_properties(path)
                } else {
                    Task::none()
                }
            }
            ContextAction::Pin => {
                if let Some(path) = target {
                    self.pin(path)
                } else {
                    self.pin_current()
                }
                Task::none()
            }
            ContextAction::NewFolder => self.start_create(CreateKind::Folder),
            ContextAction::NewFile => self.start_create(CreateKind::File),
            ContextAction::Refresh => self.refresh(),
            ContextAction::SelectAll => {
                self.select_all();
                Task::none()
            }
        }
    }

    fn pin_current(&mut self) {
        self.pin(self.cwd.clone());
    }

    fn pin(&mut self, path: PathBuf) {
        if self.pins.iter().any(|pinned| pinned == &path) {
            self.toast_info("This folder is already pinned.");
            return;
        }
        self.pins.push(path);
        save_pins(&self.pins);
        self.toast_success("Folder pinned to the sidebar.");
    }

    fn unpin(&mut self, path: PathBuf) {
        self.pins.retain(|pinned| pinned != &path);
        save_pins(&self.pins);
        self.toast_info("Pin removed.");
    }

    // -----------------------------------------------------------------------
    // Keyboard
    // -----------------------------------------------------------------------

    fn handle_key(&mut self, key: Key, modifiers: Modifiers) -> Task<Message> {
        self.modifiers = modifiers;

        if self.modal.is_some() {
            if matches!(key.as_ref(), Key::Named(Named::Escape)) {
                self.modal = None;
            }
            return Task::none();
        }

        if self.context_menu.is_some() && matches!(key.as_ref(), Key::Named(Named::Escape)) {
            self.context_menu = None;
            return Task::none();
        }

        if self.header_menu && matches!(key.as_ref(), Key::Named(Named::Escape)) {
            self.header_menu = false;
            return Task::none();
        }

        let control = modifiers.control();
        let shift = modifiers.shift();
        let alt = modifiers.alt();

        match key.as_ref() {
            Key::Named(Named::Escape) => {
                if self.search_editing {
                    self.search_editing = false;
                    self.filter.clear();
                    self.rebuild_visible();
                } else if self.path_editing {
                    self.path_editing = false;
                } else if !self.filter.is_empty() {
                    self.filter.clear();
                    self.rebuild_visible();
                } else {
                    self.selection.clear();
                }
                Task::none()
            }
            Key::Named(Named::Enter) if !self.path_editing => self.open_focused(),
            Key::Named(Named::ArrowDown) => {
                self.move_focus(if self.view_mode == ViewMode::Grid {
                    FocusStep::GridRight
                } else {
                    FocusStep::Next
                });
                Task::none()
            }
            Key::Named(Named::ArrowUp) => {
                self.move_focus(if self.view_mode == ViewMode::Grid {
                    FocusStep::GridLeft
                } else {
                    FocusStep::Previous
                });
                Task::none()
            }
            Key::Named(Named::ArrowLeft) if alt => self.go_back(),
            Key::Named(Named::ArrowRight) if alt => self.go_forward(),
            Key::Named(Named::ArrowLeft) => {
                self.move_focus(FocusStep::Previous);
                Task::none()
            }
            Key::Named(Named::ArrowRight) => {
                self.move_focus(FocusStep::Next);
                Task::none()
            }
            Key::Named(Named::PageUp) => {
                self.move_focus(FocusStep::PageUp);
                Task::none()
            }
            Key::Named(Named::PageDown) => {
                self.move_focus(FocusStep::PageDown);
                Task::none()
            }
            Key::Named(Named::Backspace) => self.go_back(),
            Key::Named(Named::Delete) => {
                if shift {
                    self.request_delete(true)
                } else {
                    self.trash_selection()
                }
            }
            Key::Named(Named::F2) => self.start_rename(),
            Key::Named(Named::F5) => self.refresh(),
            Key::Character(character) if control => match character.to_lowercase().as_str() {
                "a" => {
                    self.select_all();
                    Task::none()
                }
                "c" if shift => {
                    if let Some(path) = self
                        .focused
                        .clone()
                        .or_else(|| self.selected_paths().into_iter().next())
                    {
                        self.copy_path_to_clipboard(path)
                    } else {
                        Task::none()
                    }
                }
                "c" => self.copy_selection(),
                "x" => self.cut_selection(),
                "v" => self.start_paste(),
                "h" => {
                    self.show_hidden = !self.show_hidden;
                    self.loading = true;
                    self.refresh()
                }
                "r" => self.refresh(),
                "f" => {
                    self.path_editing = false;
                    self.search_editing = true;
                    self.header_menu = false;
                    iced::widget::operation::focus(SEARCH_INPUT)
                }
                "l" => {
                    self.path_input = self.cwd.display().to_string();
                    self.path_editing = true;
                    self.search_editing = false;
                    self.header_menu = false;
                    iced::widget::operation::focus(PATH_INPUT)
                }
                "n" if shift => self.start_create(CreateKind::Folder),
                "1" => {
                    self.view_mode = ViewMode::List;
                    Task::none()
                }
                "2" => {
                    self.view_mode = ViewMode::Grid;
                    Task::none()
                }
                _ => Task::none(),
            },
            _ => Task::none(),
        }
    }

    fn handle_event(&mut self, event: iced::Event) -> Task<Message> {
        match event {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key,
                modifiers,
                repeat,
                ..
            }) => {
                self.modifiers = modifiers;
                if repeat
                    && !matches!(
                        key.as_ref(),
                        Key::Named(Named::ArrowDown)
                            | Key::Named(Named::ArrowUp)
                            | Key::Named(Named::ArrowLeft)
                            | Key::Named(Named::ArrowRight)
                            | Key::Named(Named::PageUp)
                            | Key::Named(Named::PageDown)
                            | Key::Named(Named::Backspace)
                            | Key::Named(Named::Delete)
                    )
                {
                    return Task::none();
                }
                self.handle_key(key, modifiers)
            }
            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(modifiers)) => {
                self.modifiers = modifiers;
                Task::none()
            }
            iced::Event::Window(iced::window::Event::Resized(size)) => {
                self.window_size = size;
                match self.window_id {
                    Some(id) => iced::window::is_maximized(id).map(Message::MaximizedChanged),
                    None => Task::none(),
                }
            }
            iced::Event::Window(iced::window::Event::Opened { size, .. }) => {
                self.window_size = size;
                Task::none()
            }
            iced::Event::Window(iced::window::Event::Focused) => {
                self.window_focused = true;
                self.refresh()
            }
            iced::Event::Window(iced::window::Event::Unfocused) => {
                self.window_focused = false;
                self.hovered_window_control = None;
                self.modifiers = Modifiers::NONE;
                Task::none()
            }
            _ => Task::none(),
        }
    }

    // -----------------------------------------------------------------------
    // Toast helpers
    // -----------------------------------------------------------------------

    pub fn toast_info(&mut self, message: impl Into<String>) {
        self.show_toast(message.into(), ui::theme::ToastKind::Info);
    }

    pub fn toast_success(&mut self, message: impl Into<String>) {
        self.show_toast(message.into(), ui::theme::ToastKind::Success);
    }

    pub fn toast_warning(&mut self, message: impl Into<String>) {
        self.show_toast(message.into(), ui::theme::ToastKind::Warning);
    }

    pub fn toast_error(&mut self, message: impl Into<String>) {
        self.status_note = Some(message.into());
        let message = self.status_note.clone().unwrap_or_default();
        self.show_toast(message, ui::theme::ToastKind::Error);
    }

    fn show_toast(&mut self, message: String, kind: ui::theme::ToastKind) {
        let mut anim = Tween::new(0.26, 0.18);
        anim.open();
        self.toast = Some(Toast {
            message,
            kind,
            created: Instant::now(),
            anim,
            closing: false,
        });
    }

    fn begin_toast_close(&mut self) {
        if let Some(toast) = &mut self.toast {
            toast.closing = true;
            toast.anim.close();
        }
    }

    fn restart_content_anim(&mut self) {
        self.content_anim.reset(0.0);
        self.content_anim.open();
    }

    pub fn grid_columns(&self) -> usize {
        let available = (self.window_size.width - ui::theme::SIDEBAR_WIDTH - 38.0).max(140.0);
        ((available / 124.0).floor() as usize).clamp(1, 12)
    }

    pub fn is_cut(&self, path: &Path) -> bool {
        self.clipboard.is_cut(path)
    }

    // -----------------------------------------------------------------------
    // Update
    // -----------------------------------------------------------------------

    /// Which overlay currently owns the screen, if any. Used to restart the
    /// shared entrance animation when a different popup takes its place.
    fn overlay_kind(&self) -> u8 {
        if self.modal.is_some() {
            3
        } else if self.context_menu.is_some() {
            2
        } else if self.header_menu {
            1
        } else {
            0
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let overlay_before = self.overlay_kind();
        let task = self.update_inner(message);
        let overlay_after = self.overlay_kind();
        if overlay_after != 0 && overlay_after != overlay_before {
            self.overlay_anim.reset(0.0);
            self.overlay_anim.open();
        } else if overlay_after == 0 && overlay_before != 0 {
            self.overlay_anim.reset(0.0);
        }
        task
    }

    fn update_inner(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Event(event) => self.handle_event(event),
            Message::WindowOpened(id) | Message::WindowId(Some(id)) => {
                self.window_id = Some(id);
                iced::window::is_maximized(id).map(Message::MaximizedChanged)
            }
            Message::WindowId(None) => Task::none(),
            Message::DragWindow => match self.window_id {
                Some(id) => iced::window::drag(id),
                None => Task::none(),
            },
            Message::ResizeWindow(direction) => match self.window_id {
                Some(id) => iced::window::drag_resize(id, direction),
                None => Task::none(),
            },
            Message::MinimizeWindow => match self.window_id {
                Some(id) => iced::window::minimize(id, true),
                None => Task::none(),
            },
            Message::ToggleMaximize => match self.window_id {
                Some(id) => {
                    self.maximized = !self.maximized;
                    iced::window::toggle_maximize(id)
                }
                None => Task::none(),
            },
            Message::CloseWindow => match self.window_id {
                Some(id) => iced::window::close(id),
                None => Task::none(),
            },
            Message::MaximizedChanged(maximized) => {
                self.maximized = maximized;
                Task::none()
            }
            Message::CursorMoved(position) => {
                self.cursor = position;
                Task::none()
            }
            Message::DismissOverlays => {
                self.context_menu = None;
                self.header_menu = false;
                if self.modal.is_none() {
                    self.selection.clear();
                }
                Task::none()
            }
            Message::DirLoaded { path, result } => self.apply_dir_loaded(path, result),
            Message::DirSizesLoaded { path, sizes } => {
                if path == self.cwd {
                    for (dir, size) in sizes {
                        if let Some(entry) = self
                            .entries
                            .iter_mut()
                            .find(|entry| entry.is_dir && entry.path == dir)
                        {
                            entry.size = size;
                            entry.size_label = file_ops::format_bytes(size);
                        }
                    }
                    self.rebuild_visible();
                }
                Task::none()
            }
            Message::Navigate(path) => self.navigate_to(path),
            Message::NavigateRaw(raw) => {
                let path = expand_tilde(raw.trim());
                if path.is_dir() {
                    self.navigate_to(path)
                } else {
                    self.toast_error(format!("“{}” is not a folder.", path.display()));
                    Task::none()
                }
            }
            Message::Back => self.go_back(),
            Message::Forward => self.go_forward(),
            Message::Up => self.go_up(),
            Message::Refresh => {
                self.header_menu = false;
                self.refresh()
            }
            Message::StartSearch => {
                self.path_editing = false;
                self.search_editing = true;
                self.header_menu = false;
                iced::widget::operation::focus(SEARCH_INPUT)
            }
            Message::SearchEditing(editing) => {
                self.search_editing = editing;
                if !editing {
                    self.filter.clear();
                    self.rebuild_visible();
                }
                Task::none()
            }
            Message::ToggleHeaderMenu => {
                self.header_menu = !self.header_menu;
                self.context_menu = None;
                Task::none()
            }
            Message::CloseHeaderMenu => {
                self.header_menu = false;
                Task::none()
            }
            Message::WindowControlHover(control) => {
                self.hovered_window_control = control;
                Task::none()
            }
            Message::FilterChanged(query) => {
                self.filter = query;
                self.rebuild_visible();
                Task::none()
            }
            Message::ClearFilter => {
                self.filter.clear();
                self.rebuild_visible();
                Task::none()
            }
            Message::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                self.header_menu = false;
                self.loading = true;
                self.refresh()
            }
            Message::SetViewMode(mode) => {
                self.view_mode = mode;
                self.header_menu = false;
                self.restart_content_anim();
                Task::none()
            }
            Message::SortBy(key) => {
                if self.sort == key {
                    self.sort_ascending = !self.sort_ascending;
                } else {
                    self.sort = key;
                    self.sort_ascending = true;
                }
                self.rebuild_visible();
                self.restart_content_anim();
                Task::none()
            }
            Message::RowClicked(index) => {
                let Some(entry) = self.entry_at_visible(index).cloned() else {
                    return Task::none();
                };
                let now = Instant::now();
                let plain_click = !self.modifiers.control() && !self.modifiers.shift();
                let double_click = plain_click
                    && self.last_click.as_ref().is_some_and(|(path, at)| {
                        path == &entry.path && now.duration_since(*at) < Duration::from_millis(380)
                    });
                self.last_click = plain_click.then(|| (entry.path.clone(), now));
                self.clicked(index);
                if double_click {
                    self.last_click = None;
                    self.open_entry(entry.path, entry.is_dir)
                } else {
                    Task::none()
                }
            }
            Message::RowDoubleClicked(path, is_dir) => self.open_entry(path, is_dir),
            Message::RowRightClicked(index) => {
                self.open_context_for_row(index);
                Task::none()
            }
            Message::BackgroundRightClicked => {
                self.selection.clear();
                self.focused = None;
                self.position_context_menu(None);
                Task::none()
            }
            Message::CloseContext => {
                self.context_menu = None;
                Task::none()
            }
            Message::ContextAction(action) => self.run_context_action(action),
            Message::MoveFocus(step) => {
                self.move_focus(step);
                Task::none()
            }
            Message::SelectAll => {
                self.select_all();
                Task::none()
            }
            Message::ClearSelection => {
                self.selection.clear();
                Task::none()
            }
            Message::OpenFocused => self.open_focused(),
            Message::CopySelection => self.copy_selection(),
            Message::CutSelection => self.cut_selection(),
            Message::Paste => self.start_paste(),
            Message::PasteWith(policy) => {
                if let Some(Modal::Conflicts {
                    sources,
                    destination,
                    cut,
                    ..
                }) = self.modal.clone()
                {
                    self.spawn_paste(sources, destination, cut, policy)
                } else {
                    Task::none()
                }
            }
            Message::StartRename => self.start_rename(),
            Message::RenameChanged(value) => {
                if let Some(Modal::Rename { stem, .. }) = &mut self.modal {
                    *stem = value;
                }
                Task::none()
            }
            Message::SubmitRename => self.submit_rename(),
            Message::StartCreate(kind) => self.start_create(kind),
            Message::CreateChanged(value) => {
                if let Some(Modal::Create { value: current, .. }) = &mut self.modal {
                    *current = value;
                }
                Task::none()
            }
            Message::SubmitCreate => self.submit_create(),
            Message::RequestDelete { permanent } => self.request_delete(permanent),
            Message::ConfirmPermanentDelete => self.confirm_permanent_delete(),
            Message::TrashSelection => self.trash_selection(),
            Message::StartProperties(path) => self.start_properties(path),
            Message::PropertiesLoaded(result) => {
                if let Some(Modal::Properties { details, .. }) = &mut self.modal {
                    *details = Some(result);
                }
                Task::none()
            }
            Message::StartOpenWith(path) => self.start_open_with(path),
            Message::OpenWithChanged(value) => {
                if let Some(Modal::OpenWith { value: current, .. }) = &mut self.modal {
                    *current = value;
                }
                Task::none()
            }
            Message::SubmitOpenWith => self.submit_open_with(),
            Message::OpenTerminal(path) => self.open_terminal_task(path),
            Message::TerminalFinished(result) => {
                match result {
                    Ok(()) => self.toast_success("Opened foot in the selected folder."),
                    Err(err) => self.toast_error(err),
                }
                Task::none()
            }
            Message::OpenPath(path) => Task::perform(
                async move { file_ops::open_path(&path) },
                Message::OpenFinished,
            ),
            Message::ExecuteAppImage(path) => self.execute_appimage(path),
            Message::ExecuteFinished(result) => {
                match result {
                    Ok(()) => self.toast_success("AppImage executável — iniciando."),
                    Err(err) => self.toast_error(err),
                }
                Task::none()
            }
            Message::OpenFinished(result) => {
                if let Err(err) = result {
                    self.toast_error(err);
                }
                Task::none()
            }
            Message::CopyPath(path) => self.copy_path_to_clipboard(path),
            Message::OperationFinished {
                label,
                refresh,
                result,
            } => {
                match result {
                    Ok(()) => {
                        self.toast_success(label);
                        if refresh {
                            return self.refresh();
                        }
                    }
                    Err(err) => self.toast_error(err),
                }
                Task::none()
            }
            Message::PasteFinished(result) => match result {
                Ok(report) => {
                    if self.pending_cut && report.completed > 0 {
                        self.clipboard.clear();
                    }
                    self.pending_cut = false;
                    let mut text = format!("Pasted {} item(s)", report.completed);
                    if report.renamed > 0 {
                        text.push_str(&format!(", {} renamed", report.renamed));
                    }
                    if report.skipped > 0 {
                        text.push_str(&format!(", {} skipped", report.skipped));
                    }
                    self.toast_success(text);
                    self.refresh()
                }
                Err(err) => {
                    self.pending_cut = false;
                    self.toast_error(err);
                    Task::none()
                }
            },
            Message::CancelModal => {
                self.modal = None;
                self.pending_cut = false;
                Task::none()
            }
            Message::Toast(message) => {
                self.toast_info(message);
                Task::none()
            }
            Message::ToastWarning(message) => {
                self.toast_warning(message);
                Task::none()
            }
            Message::ToastError(message) => {
                self.toast_error(message);
                Task::none()
            }
            Message::ToastSuccess(message) => {
                self.toast_success(message);
                Task::none()
            }
            Message::DismissToast => {
                self.begin_toast_close();
                Task::none()
            }
            Message::AnimationTick => {
                let now = Instant::now();
                let dt = now
                    .duration_since(self.last_anim)
                    .as_secs_f32()
                    .clamp(0.001, 0.05);
                self.last_anim = now;
                self.overlay_anim.step(dt);
                self.content_anim.step(dt);

                let mut remove_toast = false;
                if let Some(toast) = &mut self.toast {
                    toast.anim.step(dt);
                    remove_toast = toast.closing && !toast.anim.is_active();
                }
                if remove_toast {
                    self.toast = None;
                }
                Task::none()
            }
            Message::ToastTick => {
                let expired = self.toast.as_ref().is_some_and(|toast| {
                    !toast.closing && toast.created.elapsed() >= TOAST_LIFETIME
                });
                if expired {
                    self.begin_toast_close();
                }
                Task::none()
            }
            Message::Tick => {
                // Keep the listing in sync with the folder on disk: creation,
                // deletion and renames bump the directory mtime.
                let latest = dir_mtime_of(&self.cwd);
                if latest.is_some() && latest != self.dir_mtime {
                    self.dir_mtime = latest;
                    return self.refresh();
                }
                Task::none()
            }
            Message::PathEditing(editing) => {
                if editing {
                    self.path_input = self.cwd.display().to_string();
                    self.path_editing = true;
                    self.search_editing = false;
                    self.header_menu = false;
                    iced::widget::operation::focus(PATH_INPUT)
                } else {
                    self.path_editing = false;
                    Task::none()
                }
            }
            Message::PathInputChanged(value) => {
                self.path_input = value;
                Task::none()
            }
            Message::SubmitPath => {
                let raw = self.path_input.trim().to_string();
                self.path_editing = false;
                if raw.is_empty() {
                    return Task::none();
                }
                let path = expand_tilde(&raw);
                if path.is_dir() {
                    self.navigate_to(path)
                } else {
                    self.toast_error(format!("“{}” is not a folder.", path.display()));
                    Task::none()
                }
            }
            Message::PinCurrent => {
                self.pin_current();
                Task::none()
            }
            Message::Unpin(path) => {
                self.unpin(path);
                Task::none()
            }
            Message::Noop => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        ui::view(self)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

pub fn expand_tilde(raw: &str) -> PathBuf {
    if raw == "~" {
        file_ops::home_dir()
    } else if let Some(rest) = raw.strip_prefix("~/") {
        file_ops::home_dir().join(rest)
    } else {
        PathBuf::from(raw)
    }
}

fn dir_mtime_of(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
}

fn normalize_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn split_stem_extension(name: &str, is_dir: bool) -> (String, Option<String>) {
    if is_dir || name.starts_with('.') && name.matches('.').count() == 1 {
        return (name.to_string(), None);
    }
    let path = Path::new(name);
    match (path.file_stem(), path.extension()) {
        (Some(stem), Some(ext)) => (
            stem.to_string_lossy().into_owned(),
            Some(ext.to_string_lossy().into_owned()),
        ),
        _ => (name.to_string(), None),
    }
}

fn pins_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| file_ops::home_dir().join(".config"))
        .join("penguimde")
        .join("files-pins")
}

fn load_pins() -> Vec<PathBuf> {
    let Ok(raw) = std::fs::read_to_string(pins_path()) else {
        return Vec::new();
    };
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .collect()
}

fn save_pins(pins: &[PathBuf]) {
    let path = pins_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let content = pins
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    if let Err(err) = std::fs::write(&path, content) {
        eprintln!("[penguimde-files] Could not save pins: {err}");
    }
}
