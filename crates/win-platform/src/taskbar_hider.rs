use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, SW_HIDE, SW_SHOW, ShowWindow,
};
use windows::core::w;

#[must_use]
pub fn find_explorer_taskbar() -> Option<HWND> {
    // SAFETY: Querying standard Shell_TrayWnd top-level handle.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() }
}

fn for_each_secondary_taskbar<F: FnMut(HWND)>(mut f: F) {
    let mut prev = HWND::default();
    loop {
        // SAFETY: Enumerating top-level Shell_SecondaryTrayWnd windows across monitors.
        let found = unsafe { FindWindowExW(None, prev, w!("Shell_SecondaryTrayWnd"), None) };
        let Ok(hwnd) = found else {
            break;
        };
        if hwnd.is_invalid() || hwnd == prev {
            break;
        }
        f(hwnd);
        prev = hwnd;
    }
}

pub fn hide_explorer_taskbar() -> bool {
    let mut any = false;
    if let Some(hwnd) = find_explorer_taskbar() {
        // SAFETY: Hiding primary Shell_TrayWnd when replacement mode is active.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        any = true;
    }
    for_each_secondary_taskbar(|hwnd| {
        // SAFETY: Hiding secondary monitor taskbar when replacement mode is active.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        any = true;
    });
    any
}

pub fn restore_explorer_taskbar() -> bool {
    let mut any = false;
    if let Some(hwnd) = find_explorer_taskbar() {
        // SAFETY: Restoring primary Shell_TrayWnd unconditionally on exit or crash recovery.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        any = true;
    }
    for_each_secondary_taskbar(|hwnd| {
        // SAFETY: Restoring secondary monitor taskbar on exit or crash recovery.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        any = true;
    });
    any
}
