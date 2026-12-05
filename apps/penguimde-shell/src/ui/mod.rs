pub mod control_center;
pub mod dock;
pub mod launcher;
pub mod overview;
pub mod top_bar;

use crate::system::apps::IconHandle;
use crate::system::hardware::HardwareStatus;
use iced::widget::{Space, container, image, mouse_area, stack, svg, text};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use penguimde_core::theme::ThemeTokens;
use penguimde_ui::fonts::bold_font;
use penguimde_ui::icons;
use penguimde_ui::theme::{MAC_BORDER_HAIRLINE, MAC_SURFACE_HOVER, MAC_TEXT_PRIMARY, with_alpha};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalMenuKind {
    System,
    File,
    Edit,
    View,
    Window,
    Help,
    Calendar,
    Volume,
    Brightness,
    Battery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Suspend,
    Reboot,
    PowerOff,
}

impl PowerAction {
    pub fn systemctl_arg(self) -> &'static str {
        match self {
            Self::Suspend => "suspend",
            Self::Reboot => "reboot",
            Self::PowerOff => "poweroff",
        }
    }

    pub fn modal_title(self) -> &'static str {
        match self {
            Self::Suspend => "Suspender a sessão agora?",
            Self::Reboot => "Tem certeza de que deseja reiniciar o computador?",
            Self::PowerOff => "Tem certeza de que deseja desligar o computador?",
        }
    }

    pub fn modal_description(self) -> &'static str {
        match self {
            Self::Suspend => {
                "A tela será bloqueada e o sistema entrará em modo de baixo consumo de energia."
            }
            Self::Reboot => {
                "Todos os aplicativos abertos serão encerrados e o sistema será reiniciado imediatamente."
            }
            Self::PowerOff => {
                "Salve seus trabalhos em andamento. Todos os aplicativos serão fechados antes do desligamento."
            }
        }
    }

    pub fn confirm_label(self) -> &'static str {
        match self {
            Self::Suspend => "Suspender",
            Self::Reboot => "Reiniciar",
            Self::PowerOff => "Desligar",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockContextTarget {
    pub name: String,
    pub app_id: String,
    pub exec: String,
    pub pinned_index: Option<usize>,
    pub running_window_id: Option<String>,
    pub running_workspace: Option<usize>,
    pub slot_index: usize,
    pub total_slots: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherContextTarget {
    pub name: String,
    pub app_id: String,
    pub exec: String,
    pub row: usize,
    pub col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceRole {
    TopBar,
    Dock,
    DockContextMenu,
    Launchpad,
    Overview,
    ControlCenter,
    GlobalMenu(GlobalMenuKind),
    ConfirmModal(PowerAction),
}

#[iced_layershell::to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    WmUpdated(crate::wm::WmSnapshot),
    HwUpdated(crate::system::hardware::HardwareStatus),
    TickClock,
    TickHardware,
    FrameTick {
        window: iced_layershell::reexport::IcedId,
        at: std::time::Instant,
    },
    DockHover(bool),
    DockItemEnter(usize),
    DockItemExit(usize),
    DockHideCheck,
    IpcReceived(penguimde_core::ipc::IpcCommand),

    // Navigation & Overlays
    SwitchWorkspace(usize),
    FocusWindow(String),
    FocusWindowOnWorkspace { id: String, workspace: Option<usize> },
    CloseWindow(String),
    MinimizeWindow(String),
    MoveWindowToWorkspace { id: String, workspace: usize },
    RunWmAction(String),
    LaunchApp(String),
    LaunchAppIndex(usize),
    DockLaunch { key: String, exec: String },

    OpenDockContextMenu(DockContextTarget),
    OpenLauncherContextMenuAt { app_idx: usize, row: usize, col: usize },
    CloseLauncherContextMenu,
    PinApp(String),
    UnpinApp(String),

    ToggleLaunchpad,
    WindowOpened(iced_layershell::reexport::IcedId),
    LaunchpadTopBarCaptured {
        generation: u64,
        screenshot: iced::window::Screenshot,
    },
    LaunchpadBackdropReady {
        generation: u64,
        wallpaper: Option<std::sync::Arc<crate::system::backdrop::WallpaperBase>>,
        backdrop: penguimde_ui::BackdropFrame,
    },
    ToggleOverview,
    OpenOverview,
    ToggleControlCenter,
    OpenGlobalMenu(GlobalMenuKind),
    CloseOverlay,
    Noop,

    // Launchpad
    LauncherQueryChanged(String),
    LauncherClearQuery,
    LauncherSubmit,
    LauncherPage(usize),
    LauncherScroll(iced::mouse::ScrollDelta),
    LauncherItemEnter(usize),
    LauncherItemExit(usize),

    // Overview
    OverviewSelectWorkspace(usize),
    OverviewEnterWorkspace(usize),
    OverviewScroll(iced::mouse::ScrollDelta),
    OverviewWinEnter(String),
    OverviewWinExit(String),
    OverviewDragStart {
        id: String,
        source_ws: usize,
    },
    OverviewDragMove(iced::Point),
    OverviewDragEnd,
    OverviewDropEnter(usize),
    OverviewDropExit(usize),

    // Control Center & Hardware
    SetVolume(u32),
    StepVolume(i32),
    ToggleMute,
    SetMicVolume(u32),
    ToggleMicMute,
    SetAudioOutput(String),
    SetAudioInput(String),
    SetBrightness(u32),
    StepBrightness(i32),
    ToggleNightLight,
    SetNightLight(bool),
    SetNightLightIntensity(u32),
    ToggleWifi,
    ToggleBluetooth,
    ToggleWifiExpand,
    WifiRescan,
    WifiSelectForPassword(String),
    WifiPasswordChanged(String),
    WifiCancelPassword,
    WifiConnect { ssid: String, password: Option<String> },
    WifiDisconnect(String),
    WifiForget(String),
    WifiActionDone(crate::system::hardware::WifiActionResult),
    ToggleBluetoothExpand,
    BluetoothRescan,
    BluetoothConnect(String),
    BluetoothDisconnect(String),
    BluetoothForget(String),
    BluetoothActionDone(crate::system::hardware::BluetoothActionResult),
    CyclePowerProfile,
    MediaAction(&'static str),
    TogglePowerConfirm,
    RequestPowerConfirm(PowerAction),
    SystemPower(&'static str),
    ReloadThemeAndConfig,
    OpenSettings,

    // Keyboard
    KeyPressed(iced::keyboard::Key),
    KeyReleased(iced::keyboard::Key),
}

pub fn dismiss_backdrop<'a>() -> Element<'a, Message> {
    mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
        .on_press(Message::CloseOverlay)
        .on_right_press(Message::CloseOverlay)
        .into()
}

pub fn animated_popup<'a>(
    popup: impl Into<Element<'a, Message>>,
    anchor_x: f32,
    anchor_y: f32,
    anim_progress: f32,
) -> Element<'a, Message> {
    let p = anim_progress.clamp(0.0, 1.0);
    let shield = mouse_area(popup).on_press(Message::Noop);
    if p < 0.999 {
        let scale = 0.92 + 0.08 * p;
        penguimde_ui::motion_box(shield)
            .anchor(anchor_x, anchor_y)
            .scale(scale)
            .interactive(p > 0.25)
            .into()
    } else {
        shield.into()
    }
}

#[inline]
fn align_anchor(align: Alignment) -> f32 {
    match align {
        Alignment::Start => 0.0,
        Alignment::Center => 0.5,
        Alignment::End => 1.0,
    }
}

pub fn backdrop_popup<'a>(
    popup: impl Into<Element<'a, Message>>,
    align_x: Alignment,
    align_y: Alignment,
    padding: Padding,
    anim_progress: f32,
) -> Element<'a, Message> {
    let animated = animated_popup(
        popup,
        align_anchor(align_x),
        align_anchor(align_y),
        anim_progress,
    );
    let positioned = container(animated)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(align_x)
        .align_y(align_y)
        .padding(padding);

    stack![dismiss_backdrop(), positioned].into()
}

pub fn app_icon<'a>(
    icon: &IconHandle,
    size: f32,
    tokens: &ThemeTokens,
) -> Element<'a, Message> {
    app_icon_with_opacity(icon, size, 1.0, tokens)
}

pub fn app_icon_with_opacity<'a>(
    icon: &IconHandle,
    size: f32,
    opacity: f32,
    tokens: &ThemeTokens,
) -> Element<'a, Message> {
    app_icon_inner(icon, None, size, opacity, tokens)
}

pub fn app_icon_borrowed_with_opacity<'a>(
    icon: &'a IconHandle,
    size: f32,
    opacity: f32,
    tokens: &ThemeTokens,
) -> Element<'a, Message> {
    app_icon_inner(icon, Some(icon), size, opacity, tokens)
}

fn app_icon_inner<'a>(
    icon: &IconHandle,
    borrowed: Option<&'a IconHandle>,
    size: f32,
    opacity: f32,
    tokens: &ThemeTokens,
) -> Element<'a, Message> {
    let alpha = opacity.clamp(0.0, 1.0);
    match icon {
        IconHandle::Svg(handle) => svg(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .opacity(alpha)
            .into(),
        IconHandle::Raster(handle) => image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .opacity(alpha)
            .into(),
        IconHandle::Glyph(ch) => {
            let label = match borrowed {
                Some(IconHandle::Glyph(b)) => text(b.as_str()),
                _ => text(ch.to_string()),
            };
            container(
                label
                    .size(size * 0.46)
                    .font(bold_font(tokens))
                    .color(with_alpha(MAC_TEXT_PRIMARY, alpha)),
            )
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(MAC_SURFACE_HOVER, alpha))),
                border: Border {
                    color: with_alpha(MAC_BORDER_HAIRLINE, alpha),
                    width: 1.0,
                    radius: (size * 0.24).into(),
                },
                ..Default::default()
            })
            .into()
        }
    }
}

/// Pre-rasterizes an in-memory monochrome SVG icon into straight RGBA without
/// scanning system fonts (`fontdb`), preventing Launchpad's first-frame stall.
pub fn rasterize_ui_svg(handle: &'static svg::Handle, px: u32) -> image::Handle {
    let size_px = px.max(8);
    let iced::advanced::svg::Data::Bytes(bytes) = handle.data() else {
        return image::Handle::from_rgba(1, 1, vec![0, 0, 0, 0]);
    };
    let opt = resvg::usvg::Options::default();
    let Ok(tree) = resvg::usvg::Tree::from_data(bytes, &opt) else {
        return image::Handle::from_rgba(1, 1, vec![0, 0, 0, 0]);
    };
    let tree_sz = tree.size();
    if tree_sz.width() <= 0.0 || tree_sz.height() <= 0.0 {
        return image::Handle::from_rgba(1, 1, vec![0, 0, 0, 0]);
    }
    let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(size_px, size_px) else {
        return image::Handle::from_rgba(1, 1, vec![0, 0, 0, 0]);
    };
    let transform = resvg::tiny_skia::Transform::from_scale(
        size_px as f32 / tree_sz.width(),
        size_px as f32 / tree_sz.height(),
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let mut rgba = pixmap.take();
    for px_chunk in rgba.as_chunks_mut::<4>().0 {
        let a = px_chunk[3];
        if a > 0 && a < 255 {
            let a16 = a as u16;
            let half = a16 / 2;
            px_chunk[0] = (((px_chunk[0] as u16) * 255 + half) / a16).min(255) as u8;
            px_chunk[1] = (((px_chunk[1] as u16) * 255 + half) / a16).min(255) as u8;
            px_chunk[2] = (((px_chunk[2] as u16) * 255 + half) / a16).min(255) as u8;
        }
    }
    image::Handle::from_rgba(size_px, size_px, rgba)
}

pub fn volume_icon(hw: &HardwareStatus) -> &'static svg::Handle {
    if hw.muted || hw.volume_pct == 0 {
        icons::volume_mute()
    } else if hw.volume_pct < 50 {
        icons::volume_low()
    } else {
        icons::volume_high()
    }
}
