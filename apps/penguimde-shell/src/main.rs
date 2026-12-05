#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod system;
mod ui;
mod wm;

use chrono::Local;
use clap::Parser;
use iced::futures::SinkExt;
use iced::futures::channel::mpsc as futures_mpsc;
use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::operation;
use iced::{Color, Element, Subscription, Task, Theme};
use iced_layershell::reexport::{
    Anchor, IcedId, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption,
};
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};
use penguimde_core::config::PenguinConfig;
use penguimde_core::ipc::{IpcCommand, send_command, socket_path};
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::animation::{SpringTransition, SpringValue, Tween};
use penguimde_ui::theme::{rgb, to_iced_theme};
use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::net::UnixListener as TokioUnixListener;
use system::apps::AppIndexer;
use system::hardware::{self, HardwareStatus};
use ui::{
    DockContextTarget, LauncherContextTarget, Message, PowerAction, SurfaceRole,
};
use wm::WmSnapshot;

#[derive(Parser, Debug)]
#[command(name = "penguimde", version, about = "Shell desktop do PenguinDE sobre o compositor rpila")]
struct Cli {
    #[arg(long, short = 'l')]
    toggle_launcher: bool,
    #[arg(long)]
    close_launcher: bool,
    #[arg(long, short = 'o')]
    toggle_overview: bool,
    #[arg(long)]
    open_overview: bool,
    #[arg(long, short = 'c')]
    toggle_control_center: bool,
    #[arg(long)]
    volume_up: bool,
    #[arg(long)]
    volume_down: bool,
    #[arg(long)]
    mute: bool,
    #[arg(long)]
    brightness_up: bool,
    #[arg(long)]
    brightness_down: bool,
    #[arg(long, short = 'r')]
    reload: bool,
    #[arg(long)]
    relaunch: bool,
    #[arg(long, short = 'q')]
    quit: bool,
}

impl Cli {
    fn to_ipc_command(&self) -> Option<IpcCommand> {
        if self.toggle_launcher {
            Some(IpcCommand::ToggleLauncher)
        } else if self.close_launcher {
            Some(IpcCommand::CloseOverlays)
        } else if self.open_overview {
            Some(IpcCommand::OpenOverview)
        } else if self.toggle_overview {
            Some(IpcCommand::ToggleOverview)
        } else if self.toggle_control_center {
            Some(IpcCommand::ToggleControlCenter)
        } else if self.volume_up {
            Some(IpcCommand::VolumeDelta(5))
        } else if self.volume_down {
            Some(IpcCommand::VolumeDelta(-5))
        } else if self.mute {
            Some(IpcCommand::MuteToggle)
        } else if self.brightness_up {
            Some(IpcCommand::BrightnessDelta(5))
        } else if self.brightness_down {
            Some(IpcCommand::BrightnessDelta(-5))
        } else if self.reload {
            Some(IpcCommand::ReloadConfig)
        } else if self.quit {
            Some(IpcCommand::Quit)
        } else {
            None
        }
    }
}

struct ShellState {
    config: Arc<PenguinConfig>,
    tokens: Arc<ThemeTokens>,
    cached_theme: Theme,
    apps: Arc<AppIndexer>,
    wm: Arc<WmSnapshot>,
    hw: Arc<HardwareStatus>,
    top_bar_id: Option<IcedId>,
    top_bar_rev: u64,
    dock_rev: u64,
    overview_rev: u64,
    surfaces: HashMap<IcedId, SurfaceRole>,
    closing_surfaces: Vec<IcedId>,
    dock_id: Option<IcedId>,
    dock_width: u32,
    dock_height: u32,
    dock_hovered: bool,
    dock_last_hover_at: Option<Instant>,
    dock_hidden: bool,
    dock_reveal: SpringValue,
    dock_hover_slot: Option<usize>,
    dock_hover_anims: Vec<SpringValue>,
    overlay_id: Option<IcedId>,
    overlay_role: Option<SurfaceRole>,
    overlay_anim: Tween,
    launchpad_anim: SpringTransition,
    launchpad_closing_for_launch: bool,
    overlay_awaiting_first_frame: bool,
    overlay_closing: bool,
    launcher_query: String,
    launcher_matches: Vec<usize>,
    launcher_page: usize,
    launcher_page_anim: SpringValue,
    launcher_selected: usize,
    launcher_kbd_active: bool,
    launcher_hover_idx: Option<usize>,
    launcher_hover_prev: Option<usize>,
    launcher_hover_anim: SpringValue,
    launcher_hover_prev_anim: SpringValue,
    launcher_ctx_anim: SpringValue,
    launcher_scroll_accum: f32,
    launcher_scroll_at: Option<Instant>,
    launchpad_backdrop: Option<penguimde_ui::BackdropFrame>,
    launchpad_capture_pending: bool,
    launchpad_capture_gen: u64,
    launchpad_raise_dock_pending: bool,
    wallpaper_base: Arc<system::backdrop::WallpaperBase>,
    wallpaper_handle: iced::widget::image::Handle,
    wallpaper_output: wm::OutputBounds,
    pila_bg_rgb: [u8; 3],
    launchpad_blur_pyramid: ui::launcher::LaunchpadBlurPyramid,
    overview_ws: usize,
    overview_ws_anim: SpringValue,
    overview_hovered_win: Option<String>,
    overview_drag: Option<ui::overview::OverviewDragState>,
    overview_scroll_accum: f32,
    overview_scroll_at: Option<Instant>,
    ws_compact_cooldown_until: Option<Instant>,
    last_pila_ws: usize,
    cc_power_confirm: Option<PowerAction>,
    cc_wifi_expanded: bool,
    cc_wifi_networks: Vec<hardware::WifiNetwork>,
    cc_wifi_scanning: bool,
    cc_wifi_connecting_ssid: Option<String>,
    cc_wifi_selected_ssid: Option<String>,
    cc_wifi_password: String,
    cc_wifi_status_msg: Option<String>,
    cc_bt_expanded: bool,
    cc_bt_devices: Vec<hardware::BluetoothDevice>,
    cc_bt_scanning: bool,
    cc_bt_connecting_mac: Option<String>,
    cc_bt_status_msg: Option<String>,
    cpu_anim: SpringValue,
    ram_anim: SpringValue,
    dock_launching: Vec<(String, Instant)>,
    last_anim_tick: Option<Instant>,
    super_tap_pending: bool,
    dock_ctx_target: Option<DockContextTarget>,
    launcher_ctx_target: Option<LauncherContextTarget>,
    clock_text: Arc<str>,
    last_app_window: Option<wm::WindowInfo>,
    active_app_profile: ui::top_bar::AppProfile,
    active_app_name: Arc<str>,
    // Night Light
    night_light_enabled: bool,
    night_light_intensity: u32,
}

const DOCK_HOTSPOT_HEIGHT: u32 = 8;
static ANIM_DRIVER_WINDOW: std::sync::Mutex<Option<IcedId>> = std::sync::Mutex::new(None);
static ANIM_RAW_ACTIVE: AtomicBool = AtomicBool::new(false);
static OVERVIEW_DRAG_RAW_ACTIVE: AtomicBool = AtomicBool::new(false);

fn is_shell_app(app_id: &str) -> bool {
    app_id.eq_ignore_ascii_case("penguimde")
        || app_id.to_ascii_lowercase().starts_with("penguimde-shell")
}

fn should_hide_dock_for(
    config: &PenguinConfig,
    wm: &WmSnapshot,
    dock_hovered: bool,
    overlay_role: Option<SurfaceRole>,
    dock_launching_empty: bool,
) -> bool {
    if !config.dock.auto_hide
        || dock_hovered
        || matches!(
            overlay_role,
            Some(SurfaceRole::DockContextMenu | SurfaceRole::Launchpad)
        )
        || !dock_launching_empty
    {
        return false;
    }
    let active_ws = wm
        .workspaces
        .iter()
        .find(|w| w.active)
        .map(|w| w.index)
        .unwrap_or(1);

    let dock_w = ui::dock::desired_width(config, wm) as i32;
    let icon_sz = config.dock.icon_size.clamp(36, 54) as i32;
    // Actual visual pill height + 10px bottom margin (excluding empty tooltip headroom).
    let dock_visual_h = icon_sz + 32;
    let out = wm.output;
    let dock_x0 = out.x + (out.width - dock_w) / 2;
    let dock_x1 = dock_x0 + dock_w;
    let dock_y1 = out.y + out.height;
    let dock_y0 = dock_y1 - dock_visual_h;

    wm.windows.iter().any(|w| {
        if w.minimized
            || (w.workspace != active_ws && w.workspace != 0)
            || is_shell_app(&w.app_id)
        {
            return false;
        }
        if w.fullscreen || w.maximized {
            return true;
        }
        if w.width <= 0 || w.height <= 0 {
            return false;
        }
        let wx1 = w.x + w.width;
        let wy1 = w.y + w.height;
        w.x < dock_x1 && wx1 > dock_x0 && w.y < dock_y1 && wy1 > dock_y0
    })
}

fn format_clock(show_seconds: bool) -> String {
    let now = Local::now();
    if show_seconds {
        now.format("%a %d %b   %H:%M:%S").to_string()
    } else {
        now.format("%a %d %b   %H:%M").to_string()
    }
}

impl ShellState {
    fn boot() -> (Self, Task<Message>) {
        let config = PenguinConfig::load();
        let tokens = ThemeTokens::load();
        let cached_theme = to_iced_theme(&tokens);
        let (apps, mut wm) = std::thread::scope(|s| {
            let h_wm = s.spawn(wm::query_snapshot);
            let apps = AppIndexer::load();
            let wm = h_wm.join().unwrap_or_default();
            (apps, wm)
        });
        let raw_active_ws = wm.workspaces.iter().find(|w| w.active).map(|w| w.index).unwrap_or(1);
        let init_plan = wm::plan_dynamic_workspaces(&wm.windows, raw_active_ws, false);
        wm.workspaces = init_plan.workspaces;
        let launcher_matches = apps.search("");
        penguimde_ui::trim_heap();
        let hw = HardwareStatus::poll_in_process();
        let active_ws = wm.workspaces.iter().find(|w| w.active).map(|w| w.index).unwrap_or(1);
        let active_ws_pos = wm
            .workspaces
            .iter()
            .position(|w| w.index == active_ws)
            .unwrap_or(0) as f32;

        let dock_id = IcedId::unique();
        let dock_width = ui::dock::desired_width(&config, &wm);
        let dock_hidden = should_hide_dock_for(&config, &wm, false, None, true);
        let dock_height = if dock_hidden {
            DOCK_HOTSPOT_HEIGHT
        } else {
            ui::dock::desired_height(&config)
        };

        let mut surfaces = HashMap::new();
        surfaces.insert(dock_id, SurfaceRole::Dock);

        let spawn_dock = Task::done(Message::NewLayerShell {
            settings: NewLayerShellSettings {
                size: Some((dock_width, dock_height)),
                exclusive_zone: Some(0),
                anchor: Anchor::Bottom,
                layer: Layer::Top,
                margin: Some((0, 0, 0, 0)),
                keyboard_interactivity: KeyboardInteractivity::None,
                output_option: OutputOption::LastOutput,
                events_transparent: false,
                namespace: Some("penguimde-dock".to_string()),
            },
            id: dock_id,
        });
        let bg_hw_poll = Task::perform(async { HardwareStatus::poll() }, Message::HwUpdated);

        let clock_text = format_clock(config.top_bar.show_clock_seconds);
        let last_app_window = wm
            .focused_window
            .as_ref()
            .filter(|w| !is_shell_app(&w.app_id))
            .cloned();
        let active_app_profile = ui::top_bar::detect_profile(last_app_window.as_ref());
        let active_app_name: Arc<str> =
            Arc::from(ui::top_bar::active_app_label(last_app_window.as_ref()));
        let launchpad_blur_pyramid =
            ui::launcher::build_launchpad_blur_pyramid(config.desktop.wallpaper_path.as_deref());
        let pila_bg_rgb = system::backdrop::query_pila_background_rgb().unwrap_or([31, 33, 38]);
        let wp_source = system::backdrop::detect_wallpaper_source(&config, None, pila_bg_rgb);
        let wallpaper_base = Arc::new(system::backdrop::build_wallpaper_base(wp_source, wm.output));
        let wallpaper_handle = system::backdrop::wallpaper_thumb_handle(&wallpaper_base);
        let wallpaper_output = wm.output;
        let initial_ram_pct = if hw.ram_total_gb > 0.0 {
            ((hw.ram_used_gb / hw.ram_total_gb) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let state = Self {
            config: Arc::new(config),
            tokens: Arc::new(tokens),
            cached_theme,
            apps: Arc::new(apps),
            wm: Arc::new(wm),
            hw: Arc::new(hw.clone()),
            top_bar_id: None,
            top_bar_rev: 1,
            dock_rev: 1,
            overview_rev: 1,
            surfaces,
            closing_surfaces: Vec::with_capacity(8),
            dock_id: Some(dock_id),
            dock_width,
            dock_height,
            dock_hovered: false,
            dock_last_hover_at: None,
            dock_hidden,
            dock_reveal: SpringValue::new(if dock_hidden { 0.0 } else { 1.0 }, 380.0, 38.5),
            dock_hover_slot: None,
            dock_hover_anims: vec![SpringValue::new(0.0, 460.0, 22.0); 24],
            overlay_id: None,
            overlay_role: None,
            overlay_anim: Tween::new(0.14, 0.10),
            launchpad_anim: SpringTransition::launchpad(),
            launchpad_closing_for_launch: false,
            overlay_awaiting_first_frame: false,
            overlay_closing: false,
            launcher_query: String::new(),
            launcher_matches,
            launcher_page: 0,
            launcher_page_anim: SpringValue::new(0.0, 340.0, 36.5),
            launcher_selected: 0,
            launcher_kbd_active: false,
            launcher_hover_idx: None,
            launcher_hover_prev: None,
            launcher_hover_anim: SpringValue::new(0.0, 460.0, 36.0),
            launcher_hover_prev_anim: SpringValue::new(0.0, 460.0, 36.0),
            launcher_ctx_anim: SpringValue::new(0.0, 520.0, 42.0),
            launcher_scroll_accum: 0.0,
            launcher_scroll_at: None,
            launchpad_backdrop: None,
            launchpad_capture_pending: false,
            launchpad_capture_gen: 0,
            launchpad_raise_dock_pending: false,
            wallpaper_base,
            wallpaper_handle,
            wallpaper_output,
            pila_bg_rgb,
            launchpad_blur_pyramid,
            overview_ws: active_ws,
            overview_ws_anim: SpringValue::new(active_ws_pos, 320.0, 35.5),
            overview_hovered_win: None,
            overview_drag: None,
            overview_scroll_accum: 0.0,
            overview_scroll_at: None,
            ws_compact_cooldown_until: None,
            last_pila_ws: active_ws,
            cc_power_confirm: None,
            cc_wifi_expanded: false,
            cc_wifi_networks: Vec::new(),
            cc_wifi_scanning: false,
            cc_wifi_connecting_ssid: None,
            cc_wifi_selected_ssid: None,
            cc_wifi_password: String::new(),
            cc_wifi_status_msg: None,
            cc_bt_expanded: false,
            cc_bt_devices: Vec::new(),
            cc_bt_scanning: false,
            cc_bt_connecting_mac: None,
            cc_bt_status_msg: None,
            cpu_anim: SpringValue::gentle(hw.cpu_pct as f32),
            ram_anim: SpringValue::gentle(initial_ram_pct),
            dock_launching: Vec::new(),
            last_anim_tick: None,
            super_tap_pending: false,
            dock_ctx_target: None,
            launcher_ctx_target: None,
            clock_text: Arc::from(clock_text),
            last_app_window,
            active_app_profile,
            active_app_name,
            night_light_enabled: config.night_light.enabled,
            night_light_intensity: config.night_light.intensity,
        };

        (state, Task::batch([spawn_dock, bg_hw_poll]))
    }

    fn has_active_animations(&self) -> bool {
        !self.dock_launching.is_empty()
            || self.overlay_anim.is_active()
            || self.launchpad_anim.is_active()
            || self.overlay_closing
            || self.dock_reveal.is_active()
            || self.dock_hover_anims.iter().any(SpringValue::is_active)
            || self.launcher_page_anim.is_active()
            || self.launcher_hover_anim.is_active()
            || self.launcher_hover_prev_anim.is_active()
            || self.launcher_ctx_anim.is_active()
            || self.overview_ws_anim.is_active()
            || self.cpu_anim.is_active()
            || self.ram_anim.is_active()
    }

    fn stamp_anim_tick(&mut self) {
        if self.last_anim_tick.is_none() {
            self.last_anim_tick = Some(Instant::now());
        }
    }

    fn close_overlay_immediately(&mut self) -> Task<Message> {
        self.cc_power_confirm = None;
        self.cc_wifi_expanded = false;
        self.cc_wifi_selected_ssid = None;
        self.cc_wifi_password.clear();
        self.cc_wifi_status_msg = None;
        self.cc_bt_expanded = false;
        self.cc_bt_status_msg = None;
        self.super_tap_pending = false;
        self.dock_ctx_target = None;
        self.launcher_ctx_target = None;
        self.launcher_hover_idx = None;
        self.launcher_hover_prev = None;
        self.launcher_hover_anim.snap_to(0.0);
        self.launcher_hover_prev_anim.snap_to(0.0);
        self.launcher_ctx_anim.snap_to(0.0);
        self.overview_hovered_win = None;
        self.overview_drag = None;
        self.overview_scroll_accum = 0.0;
        self.overview_scroll_at = None;
        self.overlay_closing = false;
        self.launchpad_closing_for_launch = false;
        self.overlay_awaiting_first_frame = false;
        self.overlay_anim.reset(0.0);
        self.launchpad_anim.reset(0.0);
        self.launchpad_backdrop = None;
        self.launchpad_raise_dock_pending = false;
        let was_launchpad = self.overlay_role == Some(SurfaceRole::Launchpad);
        if let Some(id) = self.overlay_id.take() {
            self.surfaces.remove(&id);
            self.overlay_role = None;
            self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
            self.dock_rev = self.dock_rev.wrapping_add(1);
            if self.closing_surfaces.len() >= 8 {
                self.closing_surfaces.remove(0);
            }
            self.closing_surfaces.push(id);
            let remove_task = Task::done(Message::RemoveWindow(id));
            if was_launchpad {
                let dock_sync = self.sync_dock_size();
                if let Some(dock_id) = self.dock_id {
                    return Task::batch([
                        remove_task,
                        Task::done(Message::LayerChange {
                            id: dock_id,
                            layer: Layer::Top,
                        }),
                        dock_sync,
                    ]);
                }
                return Task::batch([remove_task, dock_sync]);
            }
            remove_task
        } else {
            Task::none()
        }
    }

    fn close_overlay_task(&mut self) -> Task<Message> {
        self.close_overlay_with_mode(false)
    }

    fn close_overlay_with_mode(&mut self, for_launch: bool) -> Task<Message> {
        self.launchpad_capture_pending = false;
        self.launchpad_capture_gen = self.launchpad_capture_gen.wrapping_add(1);
        self.cc_power_confirm = None;
        self.super_tap_pending = false;
        self.launcher_ctx_target = None;
        self.launcher_ctx_anim.snap_to(0.0);
        if self.overlay_id.is_some() {
            if !self.overlay_closing {
                self.overlay_closing = true;
                self.overlay_awaiting_first_frame = false;
                if self.overlay_role == Some(SurfaceRole::Launchpad) {
                    self.launchpad_closing_for_launch = for_launch;
                    if for_launch {
                        self.launchpad_anim.set_exit_profile(540.0, 46.5);
                    } else {
                        self.launchpad_anim.set_exit_profile(480.0, 43.8);
                    }
                    self.launchpad_anim.close();
                } else {
                    self.overlay_anim.close();
                }
                self.stamp_anim_tick();
            }
            Task::none()
        } else {
            Task::none()
        }
    }

    fn open_overlay(&mut self, role: SurfaceRole, force_open: bool) -> Task<Message> {
        self.super_tap_pending = false;
        if self.overlay_role == Some(role) {
            if self.overlay_closing {
                self.overlay_closing = false;
                self.launchpad_closing_for_launch = false;
                if role == SurfaceRole::Launchpad {
                    self.launchpad_anim.open();
                } else {
                    self.overlay_anim.open();
                }
                self.stamp_anim_tick();
                return Task::none();
            }
            if force_open {
                return Task::none();
            }
            return self.close_overlay_task();
        }
        if role == SurfaceRole::Launchpad {
            if self.launchpad_capture_pending {
                if !force_open {
                    self.launchpad_capture_pending = false;
                    self.launchpad_capture_gen = self.launchpad_capture_gen.wrapping_add(1);
                }
                return Task::none();
            }
            let close_prev = self.close_overlay_immediately();
            self.launchpad_capture_pending = true;
            self.launchpad_capture_gen = self.launchpad_capture_gen.wrapping_add(1);
            let generation = self.launchpad_capture_gen;
            if let Some(bar_id) = self.top_bar_id {
                let cap_task = iced::window::screenshot(bar_id).map(move |screenshot| {
                    Message::LaunchpadTopBarCaptured {
                        generation,
                        screenshot,
                    }
                });
                return Task::batch([close_prev, cap_task]);
            }
            let cap_task = self.build_launchpad_backdrop_task(generation, None);
            return Task::batch([close_prev, cap_task]);
        }
        self.launchpad_capture_pending = false;
        self.launchpad_capture_gen = self.launchpad_capture_gen.wrapping_add(1);
        self.open_overlay_now(role)
    }

    fn open_overlay_now(&mut self, role: SurfaceRole) -> Task<Message> {
        let close_prev = self.close_overlay_immediately();
        let id = IcedId::unique();
        self.surfaces.insert(id, role);
        self.overlay_id = Some(id);
        self.overlay_role = Some(role);
        self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
        self.dock_rev = self.dock_rev.wrapping_add(1);
        self.overview_rev = self.overview_rev.wrapping_add(1);
        self.overlay_closing = false;
        self.launchpad_closing_for_launch = false;
        self.overlay_awaiting_first_frame = true;
        if role == SurfaceRole::Launchpad {
            self.launchpad_anim.reset(0.0);
            self.launchpad_anim.open();
        } else {
            self.overlay_anim = if role == SurfaceRole::Overview {
                Tween::new(0.11, 0.08)
            } else {
                Tween::new(0.14, 0.10)
            };
            self.overlay_anim.reset(0.0);
            self.overlay_anim.open();
        }
        self.stamp_anim_tick();

        let (settings, extra_task) = match role {
            SurfaceRole::Launchpad => {
                self.launcher_query.clear();
                self.launcher_matches = self.apps.search("");
                self.launcher_page = 0;
                self.launcher_page_anim.snap_to(0.0);
                self.launcher_selected = 0;
                self.launcher_kbd_active = false;
                self.launcher_hover_idx = None;
                self.launcher_hover_prev = None;
                self.launcher_hover_anim.snap_to(0.0);
                self.launcher_hover_prev_anim.snap_to(0.0);
                self.launcher_ctx_anim.snap_to(0.0);
                self.launcher_scroll_accum = 0.0;
                self.launcher_scroll_at = None;
                self.launchpad_raise_dock_pending = self.dock_id.is_some();
                let lp_settings = fullscreen_overlay_settings(
                    "penguimde-launchpad",
                    Layer::Overlay,
                    KeyboardInteractivity::Exclusive,
                );
                let focus_task = operation::focus(ui::launcher::SEARCH_INPUT_ID);
                // Reveal the dock immediately if auto-hidden; Layer::Overlay promotion runs after
                // Launchpad's first frame maps so the dock reliably stacks on top of Launchpad.
                let dock_sync = self.sync_dock_size();
                (lp_settings, Task::batch([focus_task, dock_sync]))
            }
            SurfaceRole::Overview => {
                self.overview_ws = self
                    .wm
                    .workspaces
                    .iter()
                    .find(|w| w.active)
                    .map(|w| w.index)
                    .unwrap_or(1);
                self.sync_dynamic_workspaces(true, None, true);
                let ws_pos = self
                    .wm
                    .workspaces
                    .iter()
                    .position(|w| w.index == self.overview_ws)
                    .unwrap_or(0) as f32;
                self.overview_ws_anim.snap_to(ws_pos);
                self.overview_hovered_win = None;
                self.overview_drag = None;
                self.overview_scroll_accum = 0.0;
                self.overview_scroll_at = None;
                self.overview_rev = self.overview_rev.wrapping_add(1);
                (
                    fullscreen_overlay_settings(
                        "penguimde-overview",
                        Layer::Top,
                        KeyboardInteractivity::OnDemand,
                    ),
                    Task::none(),
                )
            }
            SurfaceRole::ControlCenter => (
                fullscreen_overlay_settings(
                    "penguimde-control-center",
                    Layer::Overlay,
                    KeyboardInteractivity::OnDemand,
                ),
                Task::perform(async { HardwareStatus::poll() }, Message::HwUpdated),
            ),
            SurfaceRole::GlobalMenu(_) => (
                fullscreen_overlay_settings(
                    "penguimde-menu",
                    Layer::Overlay,
                    KeyboardInteractivity::OnDemand,
                ),
                Task::none(),
            ),
            SurfaceRole::ConfirmModal(_) => (
                fullscreen_overlay_settings(
                    "penguimde-modal",
                    Layer::Overlay,
                    KeyboardInteractivity::Exclusive,
                ),
                Task::none(),
            ),
            SurfaceRole::DockContextMenu => (
                fullscreen_overlay_settings(
                    "penguimde-dock-menu",
                    Layer::Overlay,
                    KeyboardInteractivity::OnDemand,
                ),
                Task::none(),
            ),
            SurfaceRole::TopBar | SurfaceRole::Dock => return close_prev,
        };

        let open = Task::done(Message::NewLayerShell { settings, id }).chain(extra_task);
        Task::batch([close_prev, open])
    }

    fn prune_dock_launching(&mut self, new_window_opened: bool) {
        if new_window_opened && self.dock_launching.len() == 1 {
            self.dock_launching.clear();
            return;
        }
        self.dock_launching.retain(|(key, started)| {
            if started.elapsed().as_secs_f32() > 6.0 {
                return false;
            }
            !self.wm.windows.iter().any(|w| {
                (!w.app_id.is_empty()
                    && (contains_ignore_ascii_case(&w.app_id, key)
                        || contains_ignore_ascii_case(key, &w.app_id)
                        || alnum_contains_ignore_ascii_case(&w.app_id, key)
                        || alnum_contains_ignore_ascii_case(key, &w.app_id)))
                    || alnum_contains_ignore_ascii_case(&w.title, key)
            })
        });
    }

    fn sync_dock_size(&mut self) -> Task<Message> {
        let hidden = should_hide_dock_for(
            &self.config,
            &self.wm,
            self.dock_hovered,
            self.overlay_role,
            self.dock_launching.is_empty(),
        );
        if hidden != self.dock_hidden {
            self.dock_hidden = hidden;
            self.dock_reveal.set_target(if hidden { 0.0 } else { 1.0 });
            self.stamp_anim_tick();
        }
        let keep_full = !hidden || self.dock_reveal.value > 0.005;
        if let Some(dock_id) = self.dock_id {
            let w = ui::dock::desired_width(&self.config, &self.wm);
            let h = if keep_full {
                ui::dock::desired_height(&self.config)
            } else {
                DOCK_HOTSPOT_HEIGHT
            };
            if w != self.dock_width || h != self.dock_height {
                self.dock_width = w;
                self.dock_height = h;
                return Task::done(Message::SizeChange {
                    id: dock_id,
                    size: (w, h),
                });
            }
        }
        Task::none()
    }

    fn set_app_pinned(&mut self, app_id: String, pinned: bool) -> Task<Message> {
        let id_l = app_id.to_lowercase();
        let cfg = Arc::make_mut(&mut self.config);
        if cfg.dock.pinned_apps.is_empty() {
            cfg.dock.pinned_apps = ui::dock::DEFAULT_PINNED
                .iter()
                .map(|s| (*s).to_string())
                .collect();
        }
        if pinned {
            if !id_l.is_empty()
                && !cfg
                    .dock
                    .pinned_apps
                    .iter()
                    .any(|p| p.to_lowercase() == id_l)
            {
                cfg.dock.pinned_apps.push(app_id);
                let _ = cfg.save();
            }
        } else {
            cfg.dock
                .pinned_apps
                .retain(|p| p.to_lowercase() != id_l);
            let _ = cfg.save();
        }
        self.dock_rev = self.dock_rev.wrapping_add(1);
        self.launcher_ctx_target = None;
        let mut tasks = vec![self.sync_dock_size()];
        if self.overlay_role == Some(SurfaceRole::DockContextMenu) {
            tasks.push(self.close_overlay_task());
        }
        Task::batch(tasks)
    }

    fn reload_config_and_theme(&mut self) -> Task<Message> {
        let cfg = PenguinConfig::load();
        let tokens = ThemeTokens::load();
        self.cached_theme = to_iced_theme(&tokens);
        self.clock_text = Arc::from(format_clock(cfg.top_bar.show_clock_seconds));
        self.launchpad_blur_pyramid =
            ui::launcher::build_launchpad_blur_pyramid(cfg.desktop.wallpaper_path.as_deref());
        self.pila_bg_rgb = system::backdrop::query_pila_background_rgb().unwrap_or([31, 33, 38]);
        let wp_source = system::backdrop::detect_wallpaper_source(&cfg, None, self.pila_bg_rgb);
        self.wallpaper_base =
            Arc::new(system::backdrop::build_wallpaper_base(wp_source, self.wm.output));
        self.wallpaper_handle = system::backdrop::wallpaper_thumb_handle(&self.wallpaper_base);
        self.wallpaper_output = self.wm.output;
        self.config = Arc::new(cfg);
        self.tokens = Arc::new(tokens);
        self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
        self.dock_rev = self.dock_rev.wrapping_add(1);
        self.overview_rev = self.overview_rev.wrapping_add(1);
        self.sync_dock_size()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WmUpdated(snap) => {
                let raw_active = snap.workspaces.iter().find(|w| w.active).map(|w| w.index);
                let new_window_opened = snap
                    .windows
                    .iter()
                    .any(|nw| !self.wm.windows.iter().any(|ow| ow.id == nw.id));
                let valid_focused = snap
                    .focused_window
                    .as_ref()
                    .filter(|w| !is_shell_app(&w.app_id));
                if let Some(w) = valid_focused {
                    self.last_app_window = Some(w.clone());
                    self.active_app_profile = ui::top_bar::detect_profile(Some(w));
                    self.active_app_name = Arc::from(ui::top_bar::active_app_label(Some(w)));
                } else if self.overlay_id.is_none() {
                    let prev_still_open = self
                        .last_app_window
                        .as_ref()
                        .is_some_and(|prev| snap.windows.iter().any(|w| w.id == prev.id));
                    if !prev_still_open {
                        self.last_app_window = None;
                        self.active_app_profile = ui::top_bar::AppProfile::Generic;
                        self.active_app_name = Arc::from("PenguinDE");
                    }
                }
                if let Some(ref hovered) = self.overview_hovered_win
                    && !snap.windows.iter().any(|w| w.id == hovered.as_str())
                {
                    self.overview_hovered_win = None;
                }
                self.wm = Arc::new(snap);
                if let Some(active_idx) = raw_active
                    && active_idx != self.last_pila_ws
                {
                    self.last_pila_ws = active_idx;
                    self.overview_ws = active_idx;
                }
                self.sync_dynamic_workspaces(
                    self.overlay_role == Some(SurfaceRole::Overview),
                    None,
                    true,
                );
                let target_pos = self
                    .wm
                    .workspaces
                    .iter()
                    .position(|w| w.index == self.overview_ws)
                    .unwrap_or(0) as f32;
                if self.overlay_role == Some(SurfaceRole::Overview) {
                    if (self.overview_ws_anim.target - target_pos).abs() > 0.01 {
                        self.overview_ws_anim.set_target(target_pos);
                        self.stamp_anim_tick();
                    }
                } else {
                    self.overview_ws_anim.snap_to(target_pos);
                }
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                self.dock_rev = self.dock_rev.wrapping_add(1);
                if self.overlay_role == Some(SurfaceRole::Overview) {
                    self.overview_rev = self.overview_rev.wrapping_add(1);
                }
                self.prune_dock_launching(new_window_opened);
                self.sync_dock_size()
            }
            Message::HwUpdated(hw) => {
                let ram_pct = if hw.ram_total_gb > 0.0 {
                    ((hw.ram_used_gb / hw.ram_total_gb) * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                if self.overlay_role == Some(SurfaceRole::ControlCenter) {
                    self.cpu_anim.set_target(hw.cpu_pct as f32);
                    self.ram_anim.set_target(ram_pct);
                    self.stamp_anim_tick();
                } else {
                    self.cpu_anim.snap_to(hw.cpu_pct as f32);
                    self.ram_anim.snap_to(ram_pct);
                }
                self.hw = Arc::new(hw);
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                Task::none()
            }
            Message::TickClock => {
                self.clock_text = Arc::from(format_clock(self.config.top_bar.show_clock_seconds));
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                self.prune_dock_launching(false);
                Task::none()
            }
            Message::TickHardware => {
                if self.overlay_role == Some(SurfaceRole::ControlCenter) {
                    Task::perform(async { HardwareStatus::poll() }, Message::HwUpdated)
                } else {
                    let prev = (*self.hw).clone();
                    Task::perform(
                        async move { HardwareStatus::poll_fast(Some(&prev)) },
                        Message::HwUpdated,
                    )
                }
            }
            Message::FrameTick { window, at } => {
                let driver = self.overlay_id.or(self.dock_id);
                if Some(window) != driver {
                    return Task::none();
                }

                let dt = if self.overlay_awaiting_first_frame && Some(window) == self.overlay_id {
                    self.overlay_awaiting_first_frame = false;
                    0.010
                } else {
                    self.last_anim_tick
                        .map(|prev| at.saturating_duration_since(prev).as_secs_f32())
                        .unwrap_or(1.0 / 60.0)
                        .clamp(0.001, 0.033)
                };

                let was_dock_reveal_active = self.dock_reveal.is_active();
                let had_dock_launching = !self.dock_launching.is_empty();
                let was_dock_hover_active =
                    self.dock_hover_anims.iter().any(SpringValue::is_active);

                self.overlay_anim.step(dt);
                self.launchpad_anim.step(dt);
                self.dock_reveal.step(dt);
                for anim in &mut self.dock_hover_anims {
                    anim.step(dt);
                }
                self.launcher_page_anim.step(dt);
                self.launcher_hover_anim.step(dt);
                self.launcher_hover_prev_anim.step(dt);
                self.launcher_ctx_anim.step(dt);
                self.overview_ws_anim.step(dt);
                self.cpu_anim.step(dt);
                self.ram_anim.step(dt);

                if had_dock_launching {
                    self.prune_dock_launching(false);
                }
                if was_dock_reveal_active || had_dock_launching || was_dock_hover_active {
                    self.dock_rev = self.dock_rev.wrapping_add(1);
                }

                let overlay_done = if self.overlay_role == Some(SurfaceRole::Launchpad) {
                    !self.launchpad_anim.is_active()
                } else {
                    !self.overlay_anim.is_active()
                };
                let close_task = if self.overlay_closing && overlay_done {
                    Some(self.close_overlay_immediately())
                } else {
                    None
                };
                let dock_task = if was_dock_reveal_active
                    || (had_dock_launching && self.dock_launching.is_empty())
                    || close_task.is_some()
                {
                    Some(self.sync_dock_size())
                } else {
                    None
                };

                let raise_dock_task = if self.launchpad_raise_dock_pending
                    && self.overlay_role == Some(SurfaceRole::Launchpad)
                    && !self.overlay_closing
                    && Some(window) == self.overlay_id
                {
                    self.launchpad_raise_dock_pending = false;
                    self.dock_id.map(|dock_id| {
                        Task::done(Message::LayerChange {
                            id: dock_id,
                            layer: Layer::Overlay,
                        })
                    })
                } else {
                    None
                };

                self.last_anim_tick = if self.has_active_animations() {
                    Some(at)
                } else {
                    None
                };
                let mut frame_tasks = Vec::with_capacity(3);
                if let Some(t) = close_task {
                    frame_tasks.push(t);
                }
                if let Some(t) = dock_task {
                    frame_tasks.push(t);
                }
                if let Some(t) = raise_dock_task {
                    frame_tasks.push(t);
                }
                if frame_tasks.is_empty() {
                    Task::none()
                } else if frame_tasks.len() == 1 {
                    frame_tasks.pop().unwrap()
                } else {
                    Task::batch(frame_tasks)
                }
            }
            Message::DockItemEnter(slot) => {
                self.dock_hover_slot = Some(slot);
                for (i, anim) in self.dock_hover_anims.iter_mut().enumerate() {
                    let target = if i == slot {
                        1.0
                    } else if slot.abs_diff(i) == 1 {
                        0.32
                    } else {
                        0.0
                    };
                    anim.set_target(target);
                }
                self.dock_rev = self.dock_rev.wrapping_add(1);
                self.stamp_anim_tick();
                Task::none()
            }
            Message::DockItemExit(slot) => {
                if self.dock_hover_slot == Some(slot) {
                    self.dock_hover_slot = None;
                    for anim in &mut self.dock_hover_anims {
                        anim.set_target(0.0);
                    }
                    self.dock_rev = self.dock_rev.wrapping_add(1);
                    self.stamp_anim_tick();
                }
                Task::none()
            }
            Message::DockHover(entered) => {
                if entered {
                    self.dock_hovered = true;
                    self.dock_last_hover_at = Some(Instant::now());
                    self.dock_rev = self.dock_rev.wrapping_add(1);
                    self.sync_dock_size()
                } else {
                    self.dock_hovered = false;
                    self.dock_rev = self.dock_rev.wrapping_add(1);
                    Task::perform(
                        async { tokio::time::sleep(Duration::from_millis(220)).await },
                        |_| Message::DockHideCheck,
                    )
                }
            }
            Message::DockHideCheck => {
                let expired = self
                    .dock_last_hover_at
                    .map(|t| t.elapsed() >= Duration::from_millis(200))
                    .unwrap_or(true);
                if !self.dock_hovered && expired {
                    self.sync_dock_size()
                } else {
                    Task::none()
                }
            }
            Message::IpcReceived(cmd) => match cmd {
                IpcCommand::ToggleLauncher => self.open_overlay(SurfaceRole::Launchpad, false),
                IpcCommand::CloseOverlays => self.close_overlay_task(),
                IpcCommand::OpenOverview => self.open_overlay(SurfaceRole::Overview, true),
                IpcCommand::ToggleOverview => self.open_overlay(SurfaceRole::Overview, false),
                IpcCommand::ToggleControlCenter => {
                    self.open_overlay(SurfaceRole::ControlCenter, false)
                }
                IpcCommand::VolumeDelta(d) => {
                    hardware::set_volume_delta(d);
                    let hw = Arc::make_mut(&mut self.hw);
                    hw.volume_pct = (hw.volume_pct as i32 + d).clamp(0, 150) as u32;
                    self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                    Task::none()
                }
                IpcCommand::MuteToggle => {
                    hardware::toggle_mute();
                    let hw = Arc::make_mut(&mut self.hw);
                    hw.muted = !hw.muted;
                    self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                    Task::none()
                }
                IpcCommand::BrightnessDelta(d) => {
                    hardware::set_brightness_delta(d);
                    let hw = Arc::make_mut(&mut self.hw);
                    hw.brightness_pct = (hw.brightness_pct as i32 + d).clamp(5, 100) as u32;
                    self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                    Task::none()
                }
                IpcCommand::ReloadTheme | IpcCommand::ReloadConfig => {
                    self.reload_config_and_theme()
                }
                IpcCommand::ToggleNightLight => {
                    self.night_light_enabled = !self.night_light_enabled;
                    hardware::set_night_light(self.night_light_enabled, self.night_light_intensity);
                    Task::none()
                }
                IpcCommand::SetNightLight(enabled) => {
                    self.night_light_enabled = enabled;
                    hardware::set_night_light(enabled, self.night_light_intensity);
                    Task::none()
                }
                IpcCommand::Quit => {
                    let _ = std::fs::remove_file(socket_path());
                    std::process::exit(0);
                }
            },
            Message::SwitchWorkspace(idx) => {
                wm::switch_workspace(idx);
                if self.overlay_role == Some(SurfaceRole::Overview) {
                    return self.close_overlay_task();
                }
                Task::none()
            }
            Message::FocusWindow(id) => {
                wm::focus_window(&id);
                self.close_overlay_task()
            }
            Message::FocusWindowOnWorkspace { id, workspace } => {
                if let Some(ws) = workspace {
                    let active_ws = self
                        .wm
                        .workspaces
                        .iter()
                        .find(|w| w.active)
                        .map(|w| w.index)
                        .unwrap_or(1);
                    if ws > 0 && ws != active_ws {
                        wm::switch_workspace(ws);
                    }
                }
                wm::focus_window(&id);
                self.close_overlay_task()
            }
            Message::CloseWindow(id) => {
                wm::close_window(&id);
                if self.overlay_role == Some(SurfaceRole::DockContextMenu) {
                    return self.close_overlay_task();
                }
                Task::none()
            }
            Message::MinimizeWindow(id) => {
                wm::minimize_window(&id);
                Task::none()
            }
            Message::MoveWindowToWorkspace { id, workspace } => {
                wm::move_window_to_workspace(&id, workspace);
                Task::none()
            }
            Message::RunWmAction(action) => {
                wm::run_action(&action);
                self.close_overlay_task()
            }
            Message::LaunchApp(exec) => {
                AppIndexer::launch(&exec);
                let for_launch = self.overlay_role == Some(SurfaceRole::Launchpad);
                self.close_overlay_with_mode(for_launch)
            }
            Message::LaunchAppIndex(app_idx) => {
                if let Some(app) = self.apps.apps.get(app_idx) {
                    AppIndexer::launch(&app.exec);
                }
                self.close_overlay_with_mode(true)
            }
            Message::DockLaunch { key, exec } => {
                if !self.dock_launching.iter().any(|(k, _)| k == &key) {
                    self.dock_launching.push((key, Instant::now()));
                    self.dock_rev = self.dock_rev.wrapping_add(1);
                    self.stamp_anim_tick();
                }
                AppIndexer::launch(&exec);
                self.close_overlay_task()
            }
            Message::OpenDockContextMenu(target) => {
                let task = self.open_overlay(SurfaceRole::DockContextMenu, true);
                self.dock_ctx_target = Some(target);
                task
            }
            Message::OpenLauncherContextMenuAt { app_idx, row, col } => {
                if let Some(app) = self.apps.apps.get(app_idx) {
                    self.launcher_ctx_target = Some(LauncherContextTarget {
                        name: app.name.to_string(),
                        app_id: app.app_id.to_string(),
                        exec: app.exec.to_string(),
                        row,
                        col,
                    });
                    self.launcher_ctx_anim.snap_to(0.0);
                    self.launcher_ctx_anim.set_target(1.0);
                    self.stamp_anim_tick();
                }
                Task::none()
            }
            Message::CloseLauncherContextMenu => {
                self.launcher_ctx_target = None;
                self.launcher_ctx_anim.snap_to(0.0);
                Task::none()
            }
            Message::PinApp(app_id) => self.set_app_pinned(app_id, true),
            Message::UnpinApp(app_id) => self.set_app_pinned(app_id, false),
            Message::ToggleLaunchpad => self.open_overlay(SurfaceRole::Launchpad, false),
            Message::WindowOpened(id) => {
                if self.top_bar_id.is_none()
                    && Some(id) != self.dock_id
                    && !self.surfaces.contains_key(&id)
                    && !self.closing_surfaces.contains(&id)
                {
                    self.top_bar_id = Some(id);
                }
                Task::none()
            }
            Message::LaunchpadTopBarCaptured {
                generation,
                screenshot,
            } => {
                if generation != self.launchpad_capture_gen || !self.launchpad_capture_pending {
                    return Task::none();
                }
                self.build_launchpad_backdrop_task(generation, Some(screenshot))
            }
            Message::LaunchpadBackdropReady {
                generation,
                wallpaper,
                backdrop,
            } => {
                if let Some(wp) = wallpaper {
                    self.wallpaper_handle = system::backdrop::wallpaper_thumb_handle(&wp);
                    self.wallpaper_base = wp;
                    self.wallpaper_output = self.wm.output;
                }
                if generation != self.launchpad_capture_gen || !self.launchpad_capture_pending {
                    return Task::none();
                }
                self.launchpad_capture_pending = false;
                let task = self.open_overlay_now(SurfaceRole::Launchpad);
                self.launchpad_backdrop = Some(backdrop);
                task
            }
            Message::ToggleOverview => self.open_overlay(SurfaceRole::Overview, false),
            Message::OpenOverview => self.open_overlay(SurfaceRole::Overview, true),
            Message::ToggleControlCenter => self.open_overlay(SurfaceRole::ControlCenter, false),
            Message::OpenGlobalMenu(kind) => {
                self.open_overlay(SurfaceRole::GlobalMenu(kind), false)
            }
            Message::CloseOverlay => self.close_overlay_task(),
            Message::Noop => Task::none(),
            Message::LauncherQueryChanged(q) => {
                self.launcher_matches = self.apps.search(&q);
                self.launcher_kbd_active = !q.trim().is_empty();
                self.launcher_query = q;
                self.launcher_page = 0;
                self.launcher_page_anim.set_target(0.0);
                self.launcher_selected = 0;
                self.launcher_hover_idx = None;
                self.launcher_hover_prev = None;
                self.launcher_hover_anim.snap_to(0.0);
                self.launcher_hover_prev_anim.snap_to(0.0);
                self.stamp_anim_tick();
                Task::none()
            }
            Message::LauncherClearQuery => {
                self.launcher_query.clear();
                self.launcher_matches = self.apps.search("");
                self.launcher_kbd_active = false;
                self.launcher_page = 0;
                self.launcher_page_anim.set_target(0.0);
                self.launcher_selected = 0;
                self.stamp_anim_tick();
                operation::focus(ui::launcher::SEARCH_INPUT_ID)
            }
            Message::LauncherSubmit => {
                let target_idx = self
                    .launcher_matches
                    .get(self.launcher_selected)
                    .or_else(|| self.launcher_matches.first())
                    .copied();
                if let Some(app_idx) = target_idx {
                    let exec = self.apps.apps[app_idx].exec.clone();
                    AppIndexer::launch(&exec);
                    return self.close_overlay_with_mode(true);
                }
                Task::none()
            }
            Message::LauncherPage(p) => {
                let total_pages = self.launcher_total_pages();
                let clamped = p.min(total_pages.saturating_sub(1));
                self.launcher_page = clamped;
                self.launcher_page_anim.set_target(clamped as f32);
                self.launcher_selected = clamped * ui::launcher::PER_PAGE;
                self.launcher_hover_idx = None;
                self.launcher_hover_anim.set_target(0.0);
                self.stamp_anim_tick();
                Task::none()
            }
            Message::LauncherScroll(delta) => {
                if self.overlay_closing || self.launcher_ctx_target.is_some() {
                    return Task::none();
                }
                let total_pages = self.launcher_total_pages();
                if total_pages <= 1 {
                    return Task::none();
                }
                let dy = match delta {
                    iced::mouse::ScrollDelta::Lines { x, y } => {
                        if x.abs() > y.abs() { -x } else { -y }
                    }
                    iced::mouse::ScrollDelta::Pixels { x, y } => {
                        let primary = if x.abs() > y.abs() { -x } else { -y };
                        primary / 42.0
                    }
                };
                if let Some(prev_at) = self.launcher_scroll_at
                    && prev_at.elapsed() < Duration::from_millis(220)
                {
                    return Task::none();
                }
                self.launcher_scroll_accum += dy;
                if self.launcher_scroll_accum.abs() >= 0.85 {
                    let dir = if self.launcher_scroll_accum > 0.0 { 1isize } else { -1isize };
                    self.launcher_scroll_accum = 0.0;
                    self.launcher_scroll_at = Some(Instant::now());
                    let next = (self.launcher_page as isize + dir)
                        .clamp(0, total_pages.saturating_sub(1) as isize) as usize;
                    if next != self.launcher_page {
                        return self.update(Message::LauncherPage(next));
                    }
                }
                Task::none()
            }
            Message::LauncherItemEnter(idx) => {
                if self.launcher_hover_idx != Some(idx) {
                    if let Some(prev) = self.launcher_hover_idx.take() {
                        self.launcher_hover_prev = Some(prev);
                        self.launcher_hover_prev_anim.value = self.launcher_hover_anim.value;
                        self.launcher_hover_prev_anim.velocity = self.launcher_hover_anim.velocity;
                        self.launcher_hover_prev_anim.set_target(0.0);
                    }
                    self.launcher_hover_idx = Some(idx);
                    self.launcher_hover_anim.snap_to(0.0);
                    self.launcher_hover_anim.set_target(1.0);
                    self.stamp_anim_tick();
                }
                Task::none()
            }
            Message::LauncherItemExit(idx) => {
                if self.launcher_hover_idx == Some(idx) {
                    self.launcher_hover_prev = Some(idx);
                    self.launcher_hover_prev_anim.value = self.launcher_hover_anim.value;
                    self.launcher_hover_prev_anim.velocity = self.launcher_hover_anim.velocity;
                    self.launcher_hover_prev_anim.set_target(0.0);
                    self.launcher_hover_idx = None;
                    self.launcher_hover_anim.snap_to(0.0);
                    self.stamp_anim_tick();
                }
                Task::none()
            }
            Message::OverviewSelectWorkspace(ws) => {
                self.select_overview_workspace(ws);
                Task::none()
            }
            Message::OverviewEnterWorkspace(ws) => {
                wm::switch_workspace(ws);
                self.close_overlay_task()
            }
            Message::OverviewScroll(delta) => {
                if self.overlay_closing || self.wm.workspaces.len() <= 1 {
                    return Task::none();
                }
                let delta_axis = match delta {
                    iced::mouse::ScrollDelta::Lines { x, y } => {
                        if x.abs() > y.abs() { -x } else { -y }
                    }
                    iced::mouse::ScrollDelta::Pixels { x, y } => {
                        let primary = if x.abs() > y.abs() { -x } else { -y };
                        primary / 42.0
                    }
                };
                if let Some(prev_at) = self.overview_scroll_at
                    && prev_at.elapsed() < Duration::from_millis(180)
                {
                    return Task::none();
                }
                self.overview_scroll_accum += delta_axis;
                if self.overview_scroll_accum.abs() >= 0.75 {
                    let dir = if self.overview_scroll_accum > 0.0 { 1isize } else { -1isize };
                    self.overview_scroll_accum = 0.0;
                    self.overview_scroll_at = Some(Instant::now());
                    let cur_pos = self
                        .wm
                        .workspaces
                        .iter()
                        .position(|w| w.index == self.overview_ws)
                        .unwrap_or(0) as isize;
                    let next_pos = (cur_pos + dir)
                        .clamp(0, self.wm.workspaces.len().saturating_sub(1) as isize)
                        as usize;
                    if let Some(next_ws) = self.wm.workspaces.get(next_pos).map(|w| w.index) {
                        self.select_overview_workspace(next_ws);
                    }
                }
                Task::none()
            }
            Message::OverviewWinEnter(id) => {
                if self.overview_hovered_win.as_deref() != Some(id.as_str()) {
                    self.overview_hovered_win = Some(id);
                    self.overview_rev = self.overview_rev.wrapping_add(1);
                }
                Task::none()
            }
            Message::OverviewWinExit(id) => {
                if self.overview_hovered_win.as_deref() == Some(id.as_str()) {
                    self.overview_hovered_win = None;
                    self.overview_rev = self.overview_rev.wrapping_add(1);
                }
                Task::none()
            }
            Message::OverviewDragStart { id, source_ws } => {
                self.overview_drag = Some(ui::overview::OverviewDragState {
                    window_id: id,
                    source_ws,
                    press_origin: None,
                    cursor: None,
                    is_dragging: false,
                    drop_target_ws: None,
                });
                Task::none()
            }
            Message::OverviewDragMove(pos) => {
                if let Some(ref mut drag) = self.overview_drag {
                    drag.cursor = Some(pos);
                    let origin = *drag.press_origin.get_or_insert(pos);
                    if !drag.is_dragging && pos.distance(origin) >= 6.0 {
                        drag.is_dragging = true;
                        self.overview_rev = self.overview_rev.wrapping_add(1);
                    }
                }
                Task::none()
            }
            Message::OverviewDragEnd => {
                let Some(drag) = self.overview_drag.take() else {
                    return Task::none();
                };
                if !drag.is_dragging {
                    wm::focus_window(&drag.window_id);
                    return self.close_overlay_task();
                }
                let target_ws = drag
                    .drop_target_ws
                    .or_else(|| (self.overview_ws != drag.source_ws).then_some(self.overview_ws));
                if let Some(target) = target_ws
                    && target != drag.source_ws
                {
                    self.sync_dynamic_workspaces(true, Some((drag.window_id, target)), true);
                    let target_pos = self
                        .wm
                        .workspaces
                        .iter()
                        .position(|w| w.index == self.overview_ws)
                        .unwrap_or(0) as f32;
                    if (self.overview_ws_anim.target - target_pos).abs() > 0.01 {
                        self.overview_ws_anim.set_target(target_pos);
                        self.stamp_anim_tick();
                    }
                }
                self.overview_rev = self.overview_rev.wrapping_add(1);
                Task::none()
            }
            Message::OverviewDropEnter(ws) => {
                if let Some(ref mut drag) = self.overview_drag
                    && drag.drop_target_ws != Some(ws)
                {
                    drag.drop_target_ws = Some(ws);
                    if drag.is_dragging {
                        self.overview_rev = self.overview_rev.wrapping_add(1);
                    }
                }
                Task::none()
            }
            Message::OverviewDropExit(ws) => {
                if let Some(ref mut drag) = self.overview_drag
                    && drag.drop_target_ws == Some(ws)
                {
                    drag.drop_target_ws = None;
                    if drag.is_dragging {
                        self.overview_rev = self.overview_rev.wrapping_add(1);
                    }
                }
                Task::none()
            }
            Message::SetVolume(v) => {
                Arc::make_mut(&mut self.hw).volume_pct = v;
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                hardware::set_volume_pct(v);
                Task::none()
            }
            Message::StepVolume(d) => {
                let cur = self.hw.volume_pct as i32;
                let next = (cur + d).clamp(0, 150) as u32;
                let hw = Arc::make_mut(&mut self.hw);
                hw.volume_pct = next;
                if next > 0 && hw.muted {
                    hw.muted = false;
                }
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                hardware::set_volume_pct(next);
                Task::none()
            }
            Message::ToggleMute => {
                let hw = Arc::make_mut(&mut self.hw);
                hw.muted = !hw.muted;
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                hardware::toggle_mute();
                Task::none()
            }
            Message::SetBrightness(b) => {
                let clamped = b.clamp(5, 100);
                Arc::make_mut(&mut self.hw).brightness_pct = clamped;
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                hardware::set_brightness_pct(clamped);
                Task::none()
            }
            Message::StepBrightness(d) => {
                let cur = self.hw.brightness_pct as i32;
                let next = (cur + d).clamp(5, 100) as u32;
                Arc::make_mut(&mut self.hw).brightness_pct = next;
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                hardware::set_brightness_pct(next);
                Task::none()
            }
            Message::ToggleWifi => {
                let hw = Arc::make_mut(&mut self.hw);
                let cur = hw.wifi_enabled;
                hw.wifi_enabled = !cur;
                if !hw.wifi_enabled {
                    hw.wifi_ssid = None;
                    self.cc_wifi_networks.clear();
                    self.cc_wifi_selected_ssid = None;
                    self.cc_wifi_password.clear();
                } else {
                    self.cc_wifi_scanning = true;
                }
                self.cc_wifi_status_msg = None;
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                Task::perform(hardware::toggle_wifi_async(cur), Message::WifiActionDone)
            }
            Message::ToggleWifiExpand => {
                self.cc_wifi_expanded = !self.cc_wifi_expanded;
                if self.cc_wifi_expanded {
                    self.cc_bt_expanded = false;
                    self.cc_wifi_status_msg = None;
                    if self.hw.wifi_enabled && !self.cc_wifi_scanning {
                        self.cc_wifi_scanning = true;
                        return Task::perform(
                            hardware::scan_wifi_async(true),
                            Message::WifiActionDone,
                        );
                    }
                } else {
                    self.cc_wifi_selected_ssid = None;
                    self.cc_wifi_password.clear();
                }
                Task::none()
            }
            Message::WifiRescan => {
                if !self.hw.wifi_enabled || self.cc_wifi_scanning {
                    return Task::none();
                }
                self.cc_wifi_scanning = true;
                self.cc_wifi_status_msg = None;
                Task::perform(hardware::scan_wifi_async(true), Message::WifiActionDone)
            }
            Message::WifiSelectForPassword(ssid) => {
                self.cc_wifi_selected_ssid = Some(ssid);
                self.cc_wifi_password.clear();
                self.cc_wifi_status_msg = None;
                operation::focus(ui::control_center::WIFI_PASSWORD_INPUT_ID)
            }
            Message::WifiPasswordChanged(pwd) => {
                self.cc_wifi_password = pwd;
                Task::none()
            }
            Message::WifiCancelPassword => {
                self.cc_wifi_selected_ssid = None;
                self.cc_wifi_password.clear();
                Task::none()
            }
            Message::WifiConnect { ssid, password } => {
                if ssid.trim().is_empty() {
                    return Task::none();
                }
                self.cc_wifi_connecting_ssid = Some(ssid.clone());
                self.cc_wifi_status_msg = Some(format!("Conectando a {ssid}..."));
                self.cc_wifi_selected_ssid = None;
                self.cc_wifi_password.clear();
                Task::perform(
                    hardware::connect_wifi_async(ssid, password),
                    Message::WifiActionDone,
                )
            }
            Message::WifiDisconnect(ssid) => {
                self.cc_wifi_status_msg = Some(format!("Desconectando de {ssid}..."));
                Task::perform(
                    hardware::disconnect_wifi_async(ssid),
                    Message::WifiActionDone,
                )
            }
            Message::WifiForget(ssid) => {
                self.cc_wifi_status_msg = Some(format!("Removendo {ssid}..."));
                Task::perform(
                    hardware::forget_wifi_async(ssid),
                    Message::WifiActionDone,
                )
            }
            Message::WifiActionDone(res) => {
                self.cc_wifi_scanning = false;
                self.cc_wifi_connecting_ssid = None;
                self.cc_wifi_networks = res.networks;
                self.cc_wifi_status_msg = res.status_msg;
                let hw = Arc::make_mut(&mut self.hw);
                if let Some(enabled) = res.enabled {
                    hw.wifi_enabled = enabled;
                }
                hw.wifi_ssid = res.active_ssid;
                self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                Task::none()
            }
            Message::ToggleBluetooth => {
                let hw = Arc::make_mut(&mut self.hw);
                let cur = hw.bt_enabled;
                hw.bt_enabled = !cur;
                if !hw.bt_enabled {
                    hw.bt_connected_name = None;
                    self.cc_bt_devices.clear();
                } else {
                    self.cc_bt_scanning = true;
                }
                self.cc_bt_status_msg = None;
                Task::perform(
                    hardware::toggle_bluetooth_async(cur),
                    Message::BluetoothActionDone,
                )
            }
            Message::ToggleBluetoothExpand => {
                self.cc_bt_expanded = !self.cc_bt_expanded;
                if self.cc_bt_expanded {
                    self.cc_wifi_expanded = false;
                    self.cc_wifi_selected_ssid = None;
                    self.cc_wifi_password.clear();
                    self.cc_bt_status_msg = None;
                    if self.hw.bt_enabled && !self.cc_bt_scanning {
                        self.cc_bt_scanning = true;
                        return Task::perform(
                            hardware::scan_bluetooth_async(true),
                            Message::BluetoothActionDone,
                        );
                    }
                }
                Task::none()
            }
            Message::BluetoothRescan => {
                if !self.hw.bt_enabled || self.cc_bt_scanning {
                    return Task::none();
                }
                self.cc_bt_scanning = true;
                self.cc_bt_status_msg = None;
                Task::perform(
                    hardware::scan_bluetooth_async(true),
                    Message::BluetoothActionDone,
                )
            }
            Message::BluetoothConnect(mac) => {
                self.cc_bt_connecting_mac = Some(mac.clone());
                self.cc_bt_status_msg = Some(format!("Conectando a {mac}..."));
                Task::perform(
                    hardware::connect_bluetooth_async(mac),
                    Message::BluetoothActionDone,
                )
            }
            Message::BluetoothDisconnect(mac) => {
                self.cc_bt_status_msg = Some(format!("Desconectando de {mac}..."));
                Task::perform(
                    hardware::disconnect_bluetooth_async(mac),
                    Message::BluetoothActionDone,
                )
            }
            Message::BluetoothForget(mac) => {
                self.cc_bt_status_msg = Some(format!("Removendo {mac}..."));
                Task::perform(
                    hardware::forget_bluetooth_async(mac),
                    Message::BluetoothActionDone,
                )
            }
            Message::BluetoothActionDone(res) => {
                self.cc_bt_scanning = false;
                self.cc_bt_connecting_mac = None;
                self.cc_bt_devices = res.devices;
                self.cc_bt_status_msg = res.status_msg;
                let hw = Arc::make_mut(&mut self.hw);
                if let Some(enabled) = res.enabled {
                    hw.bt_enabled = enabled;
                }
                hw.bt_connected_name = res.connected_name;
                Task::none()
            }
            Message::CyclePowerProfile => {
                let hw = Arc::make_mut(&mut self.hw);
                hardware::cycle_power_profile(&hw.power_profile);
                hw.power_profile = match hw.power_profile.as_str() {
                    "power-saver" => "balanced".to_string(),
                    "balanced" => "performance".to_string(),
                    _ => "power-saver".to_string(),
                };
                Task::none()
            }
            Message::MediaAction(act) => {
                hardware::media_action(act);
                if act == "play-pause" {
                    let hw = Arc::make_mut(&mut self.hw);
                    hw.media_playing = !hw.media_playing;
                    self.top_bar_rev = self.top_bar_rev.wrapping_add(1);
                }
                Task::none()
            }
            Message::TogglePowerConfirm => {
                self.cc_power_confirm = None;
                Task::none()
            }
            Message::RequestPowerConfirm(action) => {
                if self.overlay_role == Some(SurfaceRole::ControlCenter) {
                    self.cc_power_confirm = Some(action);
                    Task::none()
                } else {
                    self.open_overlay(SurfaceRole::ConfirmModal(action), true)
                }
            }
            Message::SystemPower(act) => {
                hardware::system_power(act);
                self.close_overlay_task()
            }
            Message::ReloadThemeAndConfig => {
                let resize_task = self.reload_config_and_theme();
                Task::batch([resize_task, self.close_overlay_task()])
            }
            Message::OpenSettings => {
                AppIndexer::launch("penguimde-settings");
                self.close_overlay_task()
            }
            Message::KeyPressed(key) => {
                if matches!(key, Key::Named(Named::Super)) {
                    if self.overlay_role == Some(SurfaceRole::Launchpad) {
                        self.super_tap_pending = true;
                    }
                    return Task::none();
                }
                self.super_tap_pending = false;
                if matches!(key, Key::Named(Named::Escape)) && self.overlay_id.is_some() {
                    if self.overview_drag.is_some() {
                        self.overview_drag = None;
                        self.overview_rev = self.overview_rev.wrapping_add(1);
                        return Task::none();
                    }
                    if self.launcher_ctx_target.is_some() {
                        self.launcher_ctx_target = None;
                        return Task::none();
                    }
                    return self.close_overlay_task();
                }
                if self.overlay_role == Some(SurfaceRole::Launchpad)
                    && !self.launcher_matches.is_empty()
                {
                    let len = self.launcher_matches.len();
                    match key {
                        Key::Named(Named::ArrowRight) => {
                            self.select_launcher_index((self.launcher_selected + 1).min(len - 1));
                        }
                        Key::Named(Named::ArrowLeft) => {
                            self.select_launcher_index(self.launcher_selected.saturating_sub(1));
                        }
                        Key::Named(Named::ArrowDown) => {
                            self.select_launcher_index(
                                (self.launcher_selected + ui::launcher::COLS).min(len - 1),
                            );
                        }
                        Key::Named(Named::ArrowUp) => {
                            self.select_launcher_index(
                                self.launcher_selected.saturating_sub(ui::launcher::COLS),
                            );
                        }
                        Key::Named(Named::PageDown) => {
                            let next_pg = (self.launcher_page + 1)
                                .min(self.launcher_total_pages().saturating_sub(1));
                            self.launcher_kbd_active = true;
                            return self.update(Message::LauncherPage(next_pg));
                        }
                        Key::Named(Named::PageUp) => {
                            let prev_pg = self.launcher_page.saturating_sub(1);
                            self.launcher_kbd_active = true;
                            return self.update(Message::LauncherPage(prev_pg));
                        }
                        Key::Named(Named::Enter) => {
                            return self.update(Message::LauncherSubmit);
                        }
                        _ => {}
                    }
                }
                if self.overlay_role == Some(SurfaceRole::Overview) {
                    let cur_pos = self
                        .wm
                        .workspaces
                        .iter()
                        .position(|w| w.index == self.overview_ws)
                        .unwrap_or(0);
                    let max_pos = self.wm.workspaces.len().saturating_sub(1);
                    match key {
                        Key::Named(Named::ArrowRight | Named::PageDown) => {
                            let next_pos = (cur_pos + 1).min(max_pos);
                            if let Some(next_ws) = self.wm.workspaces.get(next_pos).map(|w| w.index) {
                                self.select_overview_workspace(next_ws);
                            }
                        }
                        Key::Named(Named::ArrowLeft | Named::PageUp) => {
                            let prev_pos = cur_pos.saturating_sub(1);
                            if let Some(prev_ws) = self.wm.workspaces.get(prev_pos).map(|w| w.index) {
                                self.select_overview_workspace(prev_ws);
                            }
                        }
                        Key::Named(Named::Enter) => {
                            return self.update(Message::OverviewEnterWorkspace(self.overview_ws));
                        }
                        Key::Character(ref c) => {
                            if let Ok(num) = c.parse::<usize>()
                                && self.wm.workspaces.iter().any(|w| w.index == num)
                            {
                                self.select_overview_workspace(num);
                            }
                        }
                        _ => {}
                    }
                }
                Task::none()
            }
            Message::KeyReleased(key) => {
                if matches!(key, Key::Named(Named::Super))
                    && self.super_tap_pending
                    && self.overlay_role == Some(SurfaceRole::Launchpad)
                {
                    self.super_tap_pending = false;
                    return self.close_overlay_task();
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn view(&self, window: IcedId) -> Element<'_, Message> {
        if self.closing_surfaces.contains(&window) {
            return iced::widget::Space::new().into();
        }
        let role = self.surfaces.get(&window).copied().unwrap_or(SurfaceRole::TopBar);
        match role {
            SurfaceRole::TopBar => {
                let active_menu = match self.overlay_role {
                    Some(SurfaceRole::GlobalMenu(k)) => Some(k),
                    _ => None,
                };
                let cc_open = self.overlay_role == Some(SurfaceRole::ControlCenter);
                let tokens = Arc::clone(&self.tokens);
                let hw = Arc::clone(&self.hw);
                let clock_text = Arc::clone(&self.clock_text);
                let profile = self.active_app_profile;
                let app_name = Arc::clone(&self.active_app_name);
                penguimde_ui::cached_view(self.top_bar_rev, move || {
                    ui::top_bar::view(
                        Arc::clone(&tokens),
                        &hw,
                        &clock_text,
                        profile,
                        &app_name,
                        active_menu,
                        cc_open,
                    )
                })
                .into()
            }
            SurfaceRole::Dock => {
                let dock_animating = self.dock_reveal.is_active()
                    || !self.dock_launching.is_empty()
                    || self.dock_hover_anims.iter().any(SpringValue::is_active);
                if self.dock_hovered || dock_animating {
                    ui::dock::view(
                        &self.tokens,
                        &self.config,
                        &self.wm,
                        &self.apps,
                        &self.dock_launching,
                        self.overlay_role,
                        self.dock_hidden,
                        self.dock_reveal.value,
                        &self.dock_hover_anims,
                        true,
                    )
                } else {
                    let tokens = Arc::clone(&self.tokens);
                    let config = Arc::clone(&self.config);
                    let wm = Arc::clone(&self.wm);
                    let apps = Arc::clone(&self.apps);
                    let overlay_role = self.overlay_role;
                    let dock_hidden = self.dock_hidden;
                    let dock_reveal = self.dock_reveal.value;
                    penguimde_ui::cached_view(self.dock_rev, move || {
                        ui::dock::view(
                            &tokens,
                            &config,
                            &wm,
                            &apps,
                            &[],
                            overlay_role,
                            dock_hidden,
                            dock_reveal,
                            &[],
                            false,
                        )
                    })
                    .into()
                }
            }
            SurfaceRole::DockContextMenu => {
                if let Some(ref target) = self.dock_ctx_target {
                    ui::dock::context_menu_view(
                        &self.tokens,
                        target,
                        self.dock_width,
                        self.config.dock.icon_size,
                        self.overlay_anim.eased(),
                    )
                } else {
                    iced::widget::Space::new().into()
                }
            }
            SurfaceRole::Launchpad => ui::launcher::view(ui::launcher::LauncherViewProps {
                tokens: &self.tokens,
                config: &self.config,
                apps: &self.apps,
                output: self.wm.output,
                query: &self.launcher_query,
                matches: &self.launcher_matches,
                page: self.launcher_page,
                selected_idx: self.launcher_selected,
                kbd_active: self.launcher_kbd_active,
                hover_idx: self.launcher_hover_idx,
                hover_prev_idx: self.launcher_hover_prev,
                hover_anim: self.launcher_hover_anim.value,
                hover_prev_anim: self.launcher_hover_prev_anim.value,
                ctx_menu: self.launcher_ctx_target.as_ref(),
                ctx_anim: self.launcher_ctx_anim.value,
                live_backdrop: self.launchpad_backdrop.as_ref(),
                blur_pyramid: &self.launchpad_blur_pyramid,
                anim_value: self.launchpad_anim.value,
                closing: self.overlay_closing,
                closing_for_launch: self.launchpad_closing_for_launch,
                page_anim: self.launcher_page_anim.value,
            }),
            SurfaceRole::Overview => ui::overview::view(ui::overview::OverviewViewProps {
                tokens: Arc::clone(&self.tokens),
                wm: Arc::clone(&self.wm),
                apps: Arc::clone(&self.apps),
                wallpaper_handle: self.wallpaper_handle.clone(),
                blur_pyramid: self.launchpad_blur_pyramid.clone(),
                selected_ws: self.overview_ws,
                ws_anim: self.overview_ws_anim.value,
                hovered_win: self.overview_hovered_win.clone(),
                drag: self.overview_drag.clone(),
                overview_rev: self.overview_rev,
                anim_progress: self.overlay_anim.eased(),
            }),
            SurfaceRole::ControlCenter => {
                let top_bar_height = self.config.top_bar.height.clamp(28, 32);
                ui::control_center::view(ui::control_center::ControlCenterProps {
                    tokens: &self.tokens,
                    hw: &self.hw,
                    pending_power: self.cc_power_confirm,
                    top_bar_height,
                    anim_progress: self.overlay_anim.eased(),
                    cpu_pct: self.cpu_anim.value,
                    ram_pct: self.ram_anim.value,
                    wifi_expanded: self.cc_wifi_expanded,
                    wifi_networks: &self.cc_wifi_networks,
                    wifi_scanning: self.cc_wifi_scanning,
                    wifi_connecting_ssid: self.cc_wifi_connecting_ssid.as_deref(),
                    wifi_selected_ssid: self.cc_wifi_selected_ssid.as_deref(),
                    wifi_password: &self.cc_wifi_password,
                    wifi_status_msg: self.cc_wifi_status_msg.as_deref(),
                    bt_expanded: self.cc_bt_expanded,
                    bt_devices: &self.cc_bt_devices,
                    bt_scanning: self.cc_bt_scanning,
                    bt_connecting_mac: self.cc_bt_connecting_mac.as_deref(),
                    bt_status_msg: self.cc_bt_status_msg.as_deref(),
                })
            }
            SurfaceRole::GlobalMenu(kind) => {
                let top_bar_height = self.config.top_bar.height.clamp(28, 32);
                let active_win = self
                    .last_app_window
                    .as_ref()
                    .or(self.wm.focused_window.as_ref());
                ui::top_bar::dropdown_view(
                    &self.tokens,
                    kind,
                    active_win,
                    self.active_app_profile,
                    &self.hw,
                    top_bar_height,
                    self.overlay_anim.eased(),
                )
            }
            SurfaceRole::ConfirmModal(action) => ui::top_bar::confirm_modal_overlay(
                &self.tokens,
                action,
                self.overlay_anim.eased(),
            ),
        }
    }

    fn theme(&self, _window: IcedId) -> Theme {
        self.cached_theme.clone()
    }

    fn style(&self, _theme: &Theme) -> iced_layershell::reexport::core::theme::Style {
        iced_layershell::reexport::core::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: rgb(self.tokens.text_rgb),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let wm_sub = wm::subscribe_pila().map(Message::WmUpdated);

        let tick_interval = if self.config.top_bar.show_clock_seconds {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(5)
        };
        let tick_sub = iced::time::every(tick_interval).map(|_| Message::TickClock);
        let hw_sub = hardware::subscribe_hardware().map(Message::HwUpdated);

        let ipc_sub = subscribe_ipc().map(Message::IpcReceived);

        let mut subs = vec![wm_sub, tick_sub, hw_sub, ipc_sub];
        if self.top_bar_id.is_none() {
            subs.push(iced::window::open_events().map(Message::WindowOpened));
        }
        if self.overlay_id.is_some() {
            subs.push(
                iced::keyboard::listen().filter_map(|event| match event {
                    iced::keyboard::Event::KeyPressed { key, .. } => Some(Message::KeyPressed(key)),
                    iced::keyboard::Event::KeyReleased { key, .. } => {
                        Some(Message::KeyReleased(key))
                    }
                    _ => None,
                }),
            );
        }
        let anim_active = self.has_active_animations();
        let drag_active =
            self.overlay_role == Some(SurfaceRole::Overview) && self.overview_drag.is_some();
        ANIM_RAW_ACTIVE.store(anim_active, Ordering::Relaxed);
        OVERVIEW_DRAG_RAW_ACTIVE.store(drag_active, Ordering::Relaxed);

        if anim_active
            && let Some(driver) = self.overlay_id.or(self.dock_id)
            && let Ok(mut slot) = ANIM_DRIVER_WINDOW.lock()
        {
            *slot = Some(driver);
        }

        if anim_active || drag_active {
            subs.push(iced::event::listen_raw(|event, _status, window| match event {
                iced::Event::Window(iced::window::Event::RedrawRequested(at))
                    if ANIM_RAW_ACTIVE.load(Ordering::Relaxed)
                        && ANIM_DRIVER_WINDOW
                            .try_lock()
                            .ok()
                            .and_then(|g| *g)
                            == Some(window) =>
                {
                    Some(Message::FrameTick { window, at })
                }
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position })
                    if OVERVIEW_DRAG_RAW_ACTIVE.load(Ordering::Relaxed) =>
                {
                    Some(Message::OverviewDragMove(position))
                }
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )) if OVERVIEW_DRAG_RAW_ACTIVE.load(Ordering::Relaxed) => {
                    Some(Message::OverviewDragEnd)
                }
                _ => None,
            }));
        }

        Subscription::batch(subs)
    }
}

impl ShellState {
    fn build_launchpad_backdrop_task(
        &self,
        generation: u64,
        screenshot: Option<iced::window::Screenshot>,
    ) -> Task<Message> {
        let cfg = Arc::clone(&self.config);
        let cur_wp = Arc::clone(&self.wallpaper_base);
        let cur_out = self.wallpaper_output;
        let output = self.wm.output;
        let fallback_rgb = self.pila_bg_rgb;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let source =
                        system::backdrop::detect_wallpaper_source(&cfg, None, fallback_rgb);
                    let (updated_wp, wp_ref) = if source != cur_wp.source || output != cur_out {
                        let fresh =
                            Arc::new(system::backdrop::build_wallpaper_base(source, output));
                        (Some(Arc::clone(&fresh)), fresh)
                    } else {
                        (None, cur_wp)
                    };
                    let backdrop =
                        system::backdrop::compose_launchpad_backdrop(&wp_ref, screenshot.as_ref());
                    Message::LaunchpadBackdropReady {
                        generation,
                        wallpaper: updated_wp,
                        backdrop,
                    }
                })
                .await
                .ok()
            },
            |opt| opt.unwrap_or(Message::Noop),
        )
    }

    #[inline]
    fn launcher_total_pages(&self) -> usize {
        if self.launcher_matches.is_empty() {
            1
        } else {
            (self.launcher_matches.len() - 1) / ui::launcher::PER_PAGE + 1
        }
    }

    fn select_launcher_index(&mut self, idx: usize) {
        self.launcher_kbd_active = true;
        self.launcher_selected = idx;
        self.launcher_page = idx / ui::launcher::PER_PAGE;
        self.launcher_page_anim.set_target(self.launcher_page as f32);
        self.stamp_anim_tick();
    }

    fn select_overview_workspace(&mut self, ws: usize) {
        let target_pos = self
            .wm
            .workspaces
            .iter()
            .position(|w| w.index == ws)
            .unwrap_or(0) as f32;
        if ws != self.overview_ws {
            self.overview_ws = ws;
            self.last_pila_ws = ws;
            self.overview_ws_anim.set_target(target_pos);
            self.overview_rev = self.overview_rev.wrapping_add(1);
            self.stamp_anim_tick();
            wm::switch_workspace(ws);
        }
    }

    fn sync_dynamic_workspaces(
        &mut self,
        allow_compact_active_empty: bool,
        extra_move: Option<(String, usize)>,
        dispatch_pila: bool,
    ) {
        let snap = Arc::make_mut(&mut self.wm);
        let extra_id = extra_move.as_ref().map(|(id, _)| id.clone());
        if let Some((ref id, target_ws)) = extra_move {
            for w in &mut snap.windows {
                if w.id == id.as_str() {
                    w.workspace = target_ws;
                    break;
                }
            }
            if let Some(ref mut fw) = snap.focused_window
                && fw.id == id.as_str()
            {
                fw.workspace = target_ws;
            }
        }

        let cur_active_ws = snap
            .workspaces
            .iter()
            .find(|w| w.active)
            .map(|w| w.index)
            .unwrap_or(self.last_pila_ws.max(1));

        let plan = wm::plan_dynamic_workspaces(
            &snap.windows,
            cur_active_ws,
            allow_compact_active_empty,
        );

        let mut moves: Vec<(String, usize)> = Vec::new();
        if let Some(ref moved_id) = extra_id
            && let Some(moved_win) = snap.windows.iter().find(|w| w.id == moved_id.as_str())
        {
            let final_ws = if plan.compacted {
                wm::remap_workspace_index(moved_win.workspace, &plan.occupied)
            } else {
                moved_win.workspace
            };
            moves.push((moved_id.clone(), final_ws));
        }
        for (id, target) in &plan.compact_moves {
            if extra_id.as_deref() != Some(id.as_str()) {
                moves.push((id.to_string(), *target));
            }
        }

        if plan.compacted {
            for w in &mut snap.windows {
                if w.workspace >= 1 {
                    w.workspace = wm::remap_workspace_index(w.workspace, &plan.occupied);
                }
            }
            if let Some(ref mut fw) = snap.focused_window
                && fw.workspace >= 1
            {
                fw.workspace = wm::remap_workspace_index(fw.workspace, &plan.occupied);
            }
            self.last_pila_ws =
                wm::remap_workspace_index(self.last_pila_ws.max(1), &plan.occupied)
                    .clamp(1, plan.workspaces.len().max(1));
            self.overview_ws =
                wm::remap_workspace_index(self.overview_ws.max(1), &plan.occupied)
                    .clamp(1, plan.workspaces.len().max(1));
        }
        snap.workspaces = plan.workspaces;

        let in_cooldown = self
            .ws_compact_cooldown_until
            .is_some_and(|until| Instant::now() < until);

        if dispatch_pila && !moves.is_empty() && (extra_id.is_some() || !in_cooldown) {
            let restore_ws = if self.overlay_role == Some(SurfaceRole::Overview) {
                Some(self.overview_ws)
            } else {
                snap.workspaces.iter().find(|w| w.active).map(|w| w.index)
            };
            self.ws_compact_cooldown_until = Some(Instant::now() + Duration::from_millis(600));
            wm::apply_workspace_moves(moves, restore_ws);
        }
    }
}

fn fullscreen_overlay_settings(
    namespace: &str,
    layer: Layer,
    keyboard_interactivity: KeyboardInteractivity,
) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: None,
        exclusive_zone: Some(-1),
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        layer,
        margin: None,
        keyboard_interactivity,
        output_option: OutputOption::LastOutput,
        events_transparent: false,
        namespace: Some(namespace.to_string()),
    }
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

fn alnum_contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let mut needle_alnum = needle.bytes().filter(|b| b.is_ascii_alphanumeric());
    let Some(first) = needle_alnum.next() else {
        return false;
    };
    let h = haystack.as_bytes();
    for i in 0..h.len() {
        if !h[i].is_ascii_alphanumeric() || !h[i].eq_ignore_ascii_case(&first) {
            continue;
        }
        let mut hi = h[i + 1..].iter().copied().filter(|b| b.is_ascii_alphanumeric());
        let mut ni = needle.bytes().filter(|b| b.is_ascii_alphanumeric()).skip(1);
        let matched = loop {
            match (ni.next(), hi.next()) {
                (None, _) => break true,
                (Some(_), None) => break false,
                (Some(nc), Some(hc)) => {
                    if !nc.eq_ignore_ascii_case(&hc) {
                        break false;
                    }
                }
            }
        };
        if matched {
            return true;
        }
    }
    false
}

fn subscribe_ipc() -> Subscription<IpcCommand> {
    Subscription::run(|| {
        iced::stream::channel(16, |mut output: futures_mpsc::Sender<IpcCommand>| async move {
            let sock = socket_path();
            let _ = std::fs::remove_file(&sock);
            let Ok(listener) = TokioUnixListener::bind(&sock) else {
                eprintln!("[penguimde] Falha ao abrir socket IPC em {}", sock.display());
                return;
            };
            let mut buf = Vec::with_capacity(16);
            while let Ok((mut stream, _)) = listener.accept().await {
                buf.clear();
                if stream.read_to_end(&mut buf).await.is_ok()
                    && let Some(cmd) = penguimde_core::ipc::decode_command_bytes(&buf)
                    && output.send(cmd).await.is_err()
                {
                    break;
                }
            }
        })
    })
}

fn handle_relaunch() -> Result<(), String> {
    let sock = socket_path();
    if let Ok(true) = send_command(&IpcCommand::Quit) {
        // Wait for the previous instance to exit and release the IPC socket.
        let deadline = Instant::now() + Duration::from_millis(2500);
        while Instant::now() < deadline {
            if UnixStream::connect(&sock).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    let _ = std::fs::remove_file(&sock);

    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Detach into its own process group so closing the invoking terminal won't kill the shell.
    cmd.process_group(0);
    cmd.spawn().map_err(|e| format!("spawn: {e}"))?;
    Ok(())
}

fn main() -> iced_layershell::Result {
    penguimde_ui::configure_vulkan_only();
    let cli = Cli::parse();
    if cli.relaunch {
        if let Err(err) = handle_relaunch() {
            eprintln!("[penguimde] Falha ao relançar: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(cmd) = cli.to_ipc_command()
        && let Ok(true) = send_command(&cmd)
    {
        return Ok(());
    }

    let initial_cfg = PenguinConfig::load();
    let initial_tokens = ThemeTokens::load();
    let top_bar_height = initial_cfg.top_bar.height.clamp(28, 32);

    let settings = Settings {
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Active,
            anchor: Anchor::Top | Anchor::Left | Anchor::Right,
            layer: Layer::Top,
            exclusive_zone: top_bar_height as i32,
            size: Some((0, top_bar_height)),
            margin: (0, 0, 0, 0),
            keyboard_interactivity: KeyboardInteractivity::None,
            events_transparent: false,
        },
        antialiasing: true,
        ..Default::default()
    };

    let mut daemon = iced_layershell::daemon(
        ShellState::boot,
        "penguimde",
        ShellState::update,
        ShellState::view,
    )
    .settings(settings)
    .default_font(penguimde_ui::fonts::ui_font(&initial_tokens))
    .theme(ShellState::theme)
    .style(ShellState::style)
    .subscription(ShellState::subscription);
    for &font in penguimde_ui::fonts::active_fonts(&initial_tokens) {
        daemon = daemon.font(font);
    }
    daemon.run()
}

#[cfg(test)]
mod backend_bench {
    use super::*;
    use std::hint::black_box;
    use std::os::unix::net::UnixStream;

    #[test]
    fn bench_backend_baseline() {
        // 1. AppIndexer::load
        let t0 = Instant::now();
        let indexer = AppIndexer::load();
        let load_ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!("[BENCH] AppIndexer::load: {:.3} ms ({} apps)", load_ms, indexer.apps.len());

        // 2. AppIndexer::find_by_app_id (10_000 lookups)
        let mut queries: Vec<String> = indexer
            .apps
            .iter()
            .take(8)
            .map(|a| a.app_id.to_string())
            .collect();
        queries.push("nonexistent-app-xyz".to_string());
        queries.push("firefox".to_string());
        let t1 = Instant::now();
        let mut hits = 0usize;
        for i in 0..10_000 {
            let q = &queries[i % queries.len()];
            if black_box(indexer.find_by_app_id(black_box(q))).is_some() {
                hits += 1;
            }
        }
        let find_ms = t1.elapsed().as_secs_f64() * 1000.0;
        println!("[BENCH] find_by_app_id x10000: {:.3} ms (hits={})", find_ms, hits);

        // 3. AppIndexer::search (200 queries)
        let search_queries = ["", "f", "fi", "fire", "set", "term", "code", "xyz123"];
        let t2 = Instant::now();
        let mut total_matches = 0usize;
        for i in 0..200 {
            let q = search_queries[i % search_queries.len()];
            total_matches += black_box(indexer.search(black_box(q))).len();
        }
        let search_ms = t2.elapsed().as_secs_f64() * 1000.0;
        println!("[BENCH] search x200: {:.3} ms (total_matches={})", search_ms, total_matches);

        // 4. HardwareStatus::poll_fast (10 iterations)
        let prev = HardwareStatus::poll_fast(None);
        let t3 = Instant::now();
        for _ in 0..10 {
            black_box(HardwareStatus::poll_fast(Some(&prev)));
        }
        let poll_fast_ms = t3.elapsed().as_secs_f64() * 1000.0;
        println!("[BENCH] HardwareStatus::poll_fast x10: {:.3} ms ({:.3} ms/poll)", poll_fast_ms, poll_fast_ms / 10.0);

        // 4b. HardwareStatus::poll_in_process (1000 iterations)
        let t3b = Instant::now();
        for _ in 0..1_000 {
            black_box(HardwareStatus::poll_in_process());
        }
        let poll_inproc_ms = t3b.elapsed().as_secs_f64() * 1000.0;
        println!("[BENCH] HardwareStatus::poll_in_process x1000: {:.3} ms ({:.4} ms/poll)", poll_inproc_ms, poll_inproc_ms / 1000.0);

        // 5. HardwareStatus::poll (3 iterations)
        let t4 = Instant::now();
        for _ in 0..3 {
            black_box(HardwareStatus::poll());
        }
        let poll_full_ms = t4.elapsed().as_secs_f64() * 1000.0;
        println!("[BENCH] HardwareStatus::poll x3: {:.3} ms ({:.3} ms/poll)", poll_full_ms, poll_full_ms / 3.0);

        // 6. IPC encode + decode over UnixStream::pair (2000 round-trips)
        let cmds = [
            IpcCommand::ToggleLauncher,
            IpcCommand::VolumeDelta(5),
            IpcCommand::ReloadConfig,
        ];
        let t5 = Instant::now();
        let mut decoded = 0usize;
        let mut buf = [0u8; 5];
        for i in 0..2_000 {
            let (mut tx, rx) = UnixStream::pair().unwrap();
            let payload = penguimde_core::ipc::encode_command(&cmds[i % cmds.len()], &mut buf);
            use std::io::Write;
            tx.write_all(payload).unwrap();
            drop(tx);
            if black_box(penguimde_core::ipc::decode_command(rx)).is_some() {
                decoded += 1;
            }
        }
        let ipc_ms = t5.elapsed().as_secs_f64() * 1000.0;
        println!("[BENCH] IPC encode+decode x2000: {:.3} ms (decoded={})", ipc_ms, decoded);
    }
}
