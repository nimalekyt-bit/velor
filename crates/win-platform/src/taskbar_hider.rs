use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetShellWindow, GetWindowThreadProcessId, IsWindowVisible, SW_HIDE, SW_SHOW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
};
use windows::core::w;

static TASKBAR_HIDDEN_BY_PROCESS: AtomicBool = AtomicBool::new(false);
static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);
static GUARD_INSTALLED: AtomicBool = AtomicBool::new(false);

#[must_use]
pub fn find_explorer_taskbar() -> Option<HWND> {
    let self_pid = std::process::id();
    // The watchdog has its own PID. Do not mistake Velor's tray proxy for Explorer.
    let mut shell_pid = 0;
    // SAFETY: the shell window belongs to the current interactive desktop.
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell_pid)) };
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
        if pid != 0 && pid != self_pid && (shell_pid == 0 || pid == shell_pid) {
            return Some(hwnd);
        }
        prev = hwnd;
    }
}

#[must_use]
pub fn find_secondary_taskbars() -> Vec<HWND> {
    let mut result = Vec::new();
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
        result.push(hwnd);
        prev = hwnd;
    }
    result
}

#[must_use]
pub fn was_taskbar_hidden() -> bool {
    TASKBAR_HIDDEN_BY_PROCESS.load(Ordering::Relaxed)
}

#[must_use]
pub fn is_shutdown_requested() -> bool {
    SHUTDOWN_REQUESTED.load(Ordering::Relaxed)
}

unsafe fn show_taskbar_hwnd(hwnd: HWND) {
    // SAFETY: Restoring Shell_TrayWnd / Shell_SecondaryTrayWnd visibility and forcing repaint.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

pub fn hide_explorer_taskbar() -> bool {
    let Some(primary) = find_explorer_taskbar() else {
        return false;
    };
    let mut verified = true;
    for hwnd in std::iter::once(primary).chain(find_secondary_taskbars()) {
        if crate::watchdog::revoked() {
            return false;
        }
        // SAFETY: Shell handles are only borrowed for the visibility check.
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
                if crate::watchdog::revoked() {
                    show_taskbar_hwnd(hwnd);
                    return false;
                }
                if !IsWindowVisible(hwnd).as_bool() {
                    TASKBAR_HIDDEN_BY_PROCESS.store(true, Ordering::SeqCst);
                } else {
                    verified = false;
                }
            }
        }
    }
    verified
}

/// An Explorer UI stall must not prevent the watchdog from reaching the
/// remaining displays, restoring rcWork and releasing the desktop lease.
pub(crate) fn restore_explorer_async() {
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS, ShowWindowAsync,
    };
    for hwnd in find_explorer_taskbar()
        .into_iter()
        .chain(find_secondary_taskbars())
    {
        // SAFETY: send a non-blocking show request to the owning Explorer thread.
        unsafe {
            let _ = ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
        }
    }
    // Bound the wait for Explorer before deriving a fallback work area for
    // an output whose saved rectangle is invalid after a DPI/topology change.
    for _ in 0..20 {
        if find_explorer_taskbar().is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd).as_bool() })
            && find_secondary_taskbars()
                .iter()
                .all(|hwnd| unsafe { IsWindowVisible(*hwnd).as_bool() })
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

pub fn restore_explorer_taskbar() -> bool {
    let mut any = false;
    if let Some(hwnd) = find_explorer_taskbar() {
        // SAFETY: Restoring primary Shell_TrayWnd unconditionally on exit or crash recovery.
        unsafe { show_taskbar_hwnd(hwnd) };
        any = true;
    }
    for hwnd in find_secondary_taskbars() {
        // SAFETY: Restoring secondary monitor taskbar on exit or crash recovery.
        unsafe { show_taskbar_hwnd(hwnd) };
        any = true;
    }
    TASKBAR_HIDDEN_BY_PROCESS.store(false, Ordering::SeqCst);
    any
}

pub fn install_shutdown_guard() {
    if GUARD_INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: Installing standard Win32 console control handler for Ctrl+C/close/logoff/shutdown.
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
    }
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if was_taskbar_hidden() {
            let _ = restore_explorer_taskbar();
            crate::appbar::restore_default_work_area();
        }
        prev_hook(info);
    }));
}

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
    if was_taskbar_hidden() {
        let _ = restore_explorer_taskbar();
        crate::appbar::restore_default_work_area();
    }
    if ctrl_type == CTRL_C_EVENT || ctrl_type == CTRL_BREAK_EVENT {
        BOOL(1)
    } else {
        BOOL(0)
    }
}
