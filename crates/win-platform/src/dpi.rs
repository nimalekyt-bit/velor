use core_types::ScaleFactor;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};

pub fn enable_per_monitor_dpi_v2() {
    // SAFETY: Standard process-wide DPI awareness setup called once at startup.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[must_use]
pub fn scale_for_window(hwnd: HWND) -> ScaleFactor {
    // SAFETY: GetDpiForWindow handles valid HWNDs and returns 96 on fallback.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    ScaleFactor::from_dpi(if dpi == 0 { 96 } else { dpi })
}
