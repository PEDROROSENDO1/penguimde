pub mod animation;
pub mod blur;
pub mod cached_view;
pub mod components;
pub mod fonts;
pub mod icons;
pub mod motion;
pub mod theme;

pub use blur::{BackdropBlurConfig, BackdropFrame, BackdropPixelFormat, backdrop_blur};
pub use cached_view::{CachedView, cached_view};
pub use motion::{MotionBox, motion_box};
pub use penguimde_core::theme::ThemeTokens;

/// Forces `wgpu` to initialize the Vulkan backend only, prefer integrated
/// low-power GPUs on Linux (avoiding Mesa EGL/OpenGL probing and dGPU wakeups),
/// and use non-blocking `Mailbox` presentation on Wayland so multi-surface
/// `iced_layershell` updates never stall on `Fifo` swapchain locks.
///
/// Must be called at the very start of `main()` before spawning threads.
pub fn configure_vulkan_only() {
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // SAFETY: Called single-threaded at process startup before Iced/tokio starts.
        unsafe {
            std::env::set_var("WGPU_BACKEND", "vulkan");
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
