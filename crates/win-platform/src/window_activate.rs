use core_types::WindowId;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, GWL_EXSTYLE, GetForegroundWindow,
    GetLastActivePopup, GetWindowLongPtrW, GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOP,
    HWND_TOPMOST, IsIconic, IsWindow, IsWindowVisible, SC_RESTORE, SMTO_ABORTIFHUNG, SMTO_NORMAL,
    SW_MINIMIZE, SW_RESTORE, SW_SHOW, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SendMessageTimeoutW,
    SetForegroundWindow, SetWindowPos, ShowWindow, ShowWindowAsync, SwitchToThisWindow,
    WM_SYSCOMMAND, WS_EX_TOPMOST,
};

unsafe fn resolve_target_hwnd(hwnd: HWND) -> HWND {
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return hwnd;
        }
        let popup = GetLastActivePopup(hwnd);
        if !popup.0.is_null() && IsWindow(popup).as_bool() && IsWindowVisible(popup).as_bool() {
            popup
        } else {
            hwnd
        }
    }
}

unsafe fn restore_if_minimized(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = SendMessageTimeoutW(
                hwnd,
                WM_SYSCOMMAND,
                WPARAM(SC_RESTORE as usize),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_NORMAL,
                150,
                None,
            );
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
}

unsafe fn pop_z_order(target: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
    unsafe {
        let _ = SetWindowPos(target, HWND_TOPMOST, 0, 0, 0, 0, flags);
        let _ = SetWindowPos(target, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
        let _ = SetForegroundWindow(target);
    }
}

unsafe fn bring_window_to_foreground(hwnd: HWND) {
    unsafe {
        if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
            return;
        }
        let target = resolve_target_hwnd(hwnd);
        let was_topmost = (GetWindowLongPtrW(target, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0) != 0;
        let _ = AllowSetForegroundWindow(u32::MAX);

        let cur_tid = GetCurrentThreadId();
        let fg = GetForegroundWindow();
        let fg_tid = if fg.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let target_tid = GetWindowThreadProcessId(target, None);
        let attached_fg =
            fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
        let attached_target = target_tid != 0
            && target_tid != cur_tid
            && target_tid != fg_tid
            && AttachThreadInput(cur_tid, target_tid, true).as_bool();

        restore_if_minimized(hwnd);
        if target != hwnd {
            restore_if_minimized(target);
        }
        SwitchToThisWindow(target, true);
        let _ = BringWindowToTop(target);
        let _ = SetWindowPos(
            target,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        let _ = SetForegroundWindow(target);
        let _ = SetActiveWindow(target);

        if attached_target {
            let _ = AttachThreadInput(cur_tid, target_tid, false);
        }
        if attached_fg {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }

        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            SwitchToThisWindow(hwnd, true);
        }
        if !was_topmost && GetForegroundWindow() != target {
            pop_z_order(target);
        }
    }
}

pub fn activate_or_toggle_window(window_id: WindowId) {
    let hwnd = HWND(window_id.0 as *mut std::ffi::c_void);
    // SAFETY: Activating or toggling a previously enumerated top-level HWND.
    unsafe {
        if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
            return;
        }
        let target = resolve_target_hwnd(hwnd);
        let fg = GetForegroundWindow();
        if !IsIconic(hwnd).as_bool() && !IsIconic(target).as_bool() && (fg == hwnd || fg == target)
        {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        } else {
            bring_window_to_foreground(hwnd);
        }
    }
}

pub fn activate_window(window_id: WindowId) {
    let hwnd = HWND(window_id.0 as *mut std::ffi::c_void);
    // SAFETY: Restoring (if minimized) and focusing a previously enumerated top-level HWND.
    unsafe {
        bring_window_to_foreground(hwnd);
    }
}

pub fn activate_or_toggle_app(window_id: WindowId, exe_path: &str) {
    let hwnd = HWND(window_id.0 as *mut std::ffi::c_void);
    // SAFETY: Validating whether cached HWND is still a live window handle.
    if !hwnd.0.is_null() && unsafe { IsWindow(hwnd).as_bool() } {
        activate_or_toggle_window(window_id);
        return;
    }
    let live = crate::window_tracker::enumerate_windows_for_exe(exe_path);
    if let Some(entry) = live.iter().find(|e| !e.minimized).or_else(|| live.first()) {
        activate_or_toggle_window(entry.id);
    }
}

pub fn cycle_app_windows(exe_path: &str, forward: bool) -> bool {
    let live = crate::window_tracker::enumerate_windows_for_exe(exe_path);
    if live.is_empty() {
        return false;
    }
    if live.len() == 1 {
        activate_window(live[0].id);
        return true;
    }
    // SAFETY: Reading foreground window handle to pick the next/previous window in the app group.
    let fg_raw = unsafe { GetForegroundWindow().0 as isize };
    let next_idx = if let Some(cur) = live.iter().position(|e| e.id.0 == fg_raw) {
        if forward {
            (cur + 1) % live.len()
        } else {
            (cur + live.len() - 1) % live.len()
        }
    } else {
        0
    };
    activate_window(live[next_idx].id);
    true
}
