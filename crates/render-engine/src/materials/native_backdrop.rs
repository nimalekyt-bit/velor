use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_SYSTEMBACKDROP_TYPE, DwmSetWindowAttribute};

pub fn apply_native_backdrop(hwnd: HWND, backdrop_type: i32) {
    // SAFETY: Setting standard Windows 11 DWMWA_SYSTEMBACKDROP_TYPE (ignored gracefully on Win10).
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const backdrop_type).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}
