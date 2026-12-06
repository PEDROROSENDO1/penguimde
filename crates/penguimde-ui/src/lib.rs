pub mod animation;
pub mod blur;
pub mod cached_view;
pub mod components;
pub mod fonts;
pub mod glass;
pub mod icons;
pub mod motion;
pub mod theme;

pub use blur::{
    BackdropBlur, BackdropBlurConfig, BackdropFrame, BackdropPixelFormat, backdrop_blur,
};
pub use cached_view::{CachedView, cached_view};
pub use glass::{LiquidGlassStyle, liquid_glass};
pub use motion::{MotionBox, motion_box};
pub use penguimde_core::theme::ThemeTokens;

/// Returns `true` if a Vulkan ICD manifest appears to be configured on this system.
fn has_vulkan_icd() -> bool {
    if std::env::var_os("VK_ICD_FILENAMES").is_some_and(|v| !v.is_empty())
        || std::env::var_os("VK_DRIVER_FILES").is_some_and(|v| !v.is_empty())
    {
        return true;
    }

    let mut dirs = vec![
        std::path::PathBuf::from("/usr/share/vulkan/icd.d"),
        std::path::PathBuf::from("/etc/vulkan/icd.d"),
        std::path::PathBuf::from("/usr/local/share/vulkan/icd.d"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(std::path::PathBuf::from(home).join(".local/share/vulkan/icd.d"));
    }

    dirs.into_iter().any(|dir| {
        std::fs::read_dir(dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
    })
}

/// Forces `wgpu` to initialize the Vulkan backend when a Vulkan ICD is available
/// (avoiding Mesa EGL/OpenGL probing and dGPU wakeups), falling back to `wgpu`'s
/// default backend selection (OpenGL/EGL) if no Vulkan ICD is installed, and
/// sets `Mailbox` presentation on Wayland so multi-surface `iced_layershell`
/// updates never stall on `Fifo` swapchain locks.
///
/// Must be called at the very start of `main()` before spawning threads.
pub fn configure_vulkan_only() {
    if std::env::var_os("WGPU_BACKEND").is_none() {
        if has_vulkan_icd() {
            // SAFETY: Called single-threaded at process startup before Iced/tokio starts.
            unsafe {
                std::env::set_var("WGPU_BACKEND", "vulkan");
            }
        } else {
            eprintln!(
                "[penguimde-ui] Nenhum ICD Vulkan encontrado; usando fallback automático do wgpu (OpenGL/EGL). Instale um driver Vulkan (ex.: vulkan-radeon) para habilitar Vulkan."
            );
        }
    }
    if std::env::var_os("WGPU_POWER_PREFERENCE").is_none() {
        // SAFETY: Called single-threaded at process startup before Iced/tokio starts.
        unsafe {
            std::env::set_var("WGPU_POWER_PREFERENCE", "low_power");
        }
    }
    if std::env::var_os("ICED_PRESENT_MODE").is_none() {
        // SAFETY: Called single-threaded at process startup before Iced/tokio starts.
        unsafe {
            std::env::set_var("ICED_PRESENT_MODE", "mailbox");
        }
    }
}

/// Returns unused glibc heap pages back to the Linux kernel after large
/// one-shot startup allocations (e.g., scanning thousands of icon paths).
pub fn trim_heap() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: `malloc_trim(0)` is thread-safe in glibc and releases free arena pages.
        unsafe {
            malloc_trim(0);
        }
    }
}
