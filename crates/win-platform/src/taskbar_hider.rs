use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, IsWindowVisible, SW_HIDE, SW_SHOW, ShowWindow,
};
use windows::core::w;

#[must_use]
pub fn find_explorer_taskbar() -> Option<HWND> {
    let self_pid = std::process::id();
    let mut prev = HWND::default();
    loop {
        // SAFETY: Enumerating top-level Shell_TrayWnd windows and skipping Velor's proxy window.
        let found = unsafe { FindWindowExW(None, prev, w!("Shell_TrayWnd"), None) };
        let Ok(hwnd) = found else {
            return None;
        };
        if hwnd.is_invalid() || hwnd == prev {
            return None;
        }
        let mut pid = 0_u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid != 0 && pid != self_pid {
            return Some(hwnd);
        }
        prev = hwnd;
    }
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
        // SAFETY: Hiding primary Shell_TrayWnd only when currently visible.
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        any = true;
    }
    for_each_secondary_taskbar(|hwnd| {
        // SAFETY: Hiding secondary monitor taskbar only when currently visible.
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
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
