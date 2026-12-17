use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_HIDE, SW_SHOW, ShowWindow};
use windows::core::w;

#[must_use]
pub fn find_explorer_taskbar() -> Option<HWND> {
    // SAFETY: Querying standard Shell_TrayWnd top-level handle.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() }
}

pub fn hide_explorer_taskbar() -> bool {
    if let Some(hwnd) = find_explorer_taskbar() {
        // SAFETY: Hiding Shell_TrayWnd when replacement mode is active.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        true
    } else {
        false
    }
}

pub fn restore_explorer_taskbar() -> bool {
    if let Some(hwnd) = find_explorer_taskbar() {
        // SAFETY: Restoring Shell_TrayWnd unconditionally on exit or crash recovery.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        true
    } else {
        false
    }
}
