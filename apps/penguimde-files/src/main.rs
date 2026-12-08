#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod app;
mod ops;
mod ui;

use app::FilesApp;
use iced::Size;
use penguimde_ui::fonts::{INTER_REGULAR, INTER_SEMIBOLD};

fn main() -> iced::Result {
    penguimde_ui::configure_vulkan_only();

    iced::application(FilesApp::boot, FilesApp::update, FilesApp::view)
        .title("Files — PenguinDE")
        .theme(FilesApp::theme)
        .subscription(FilesApp::subscription)
        .window(iced::window::Settings {
            size: Size::new(1180.0, 760.0),
            min_size: Some(Size::new(860.0, 480.0)),
            // Draw our own header bar (drag area + minimize/maximize/close) so
            // the compositor's server-side title bar never wastes vertical space.
            decorations: false,
            platform_specific: iced::window::settings::PlatformSpecific {
                // Must match the .desktop basename so the dock can associate the
                // window with its pinned launcher and focus it instead of
                // spawning duplicate instances.
                application_id: "penguimde-files".to_string(),
                ..Default::default()
            },
            ..Default::default()
        })
        .default_font(ui::FONT)
        .font(INTER_REGULAR)
        .font(INTER_SEMIBOLD)
        .antialiasing(true)
        .run()
}
