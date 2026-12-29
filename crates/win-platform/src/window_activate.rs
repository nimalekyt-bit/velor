use core_types::WindowId;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetLastActivePopup, IsIconic, IsWindow, IsWindowVisible, SW_MINIMIZE,
    SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindowAsync, SwitchToThisWindow,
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

// A single asynchronous restore lets the owning application run its normal
// transition. Repeating SC_RESTORE or temporarily forcing TOPMOST causes flashes.
unsafe fn bring_window_to_foreground(hwnd: HWND) {
    // SAFETY: borrowed handles are checked on this desktop before use.
    unsafe {
        if hwnd.is_invalid() || !IsWindow(hwnd).as_bool() {
            return;
        }
        let target = resolve_target_hwnd(hwnd);
        let origin = GetForegroundWindow();
        let mut pid = 0;
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid));
        for window in [Some(hwnd), (target != hwnd).then_some(target)]
            .into_iter()
            .flatten()
        {
            if IsIconic(window).as_bool() {
                use windows::Win32::Foundation::{LPARAM, WPARAM};
                use windows::Win32::UI::WindowsAndMessaging::{
                    PostMessageW, SC_RESTORE, WM_SYSCOMMAND,
                };
                if PostMessageW(
                    window,
                    WM_SYSCOMMAND,
                    WPARAM(SC_RESTORE as usize),
                    LPARAM(0),
                )
                .is_err()
                {
                    let _ = ShowWindowAsync(window, SW_RESTORE);
                }
            } else if !IsWindowVisible(window).as_bool() {
                let _ = ShowWindowAsync(window, SW_SHOW);
            }
        }
        // A minimized Electron window can still be iconic when the asynchronous
        // restore is queued. Let the shell complete that switch on the owner thread.
        let accepted = SetForegroundWindow(target).as_bool();
        if !IsIconic(target).as_bool() && (!accepted || GetForegroundWindow() != target) {
            focus_from_dock(target);
        }
        if IsIconic(hwnd).as_bool() || GetForegroundWindow() != target {
            PENDING.set(Some(Pending {
                hwnd: hwnd.0 as isize,
                pid,
                origin: origin.0 as isize,
                started: std::time::Instant::now(),
            }));
        }
    }
}

fn focus_from_dock(target: HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowThreadProcessId, HWND_TOP, IsHungAppWindow, SWP_ASYNCWINDOWPOS, SWP_NOMOVE,
        SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos,
    };
    // SAFETY: Only use the owning thread for a live, responsive window on this desktop.
    // Never pin an outside app topmost or synthesize keyboard input.
    unsafe {
        let flags = SWP_ASYNCWINDOWPOS | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
        let _ = SetWindowPos(target, HWND_TOP, 0, 0, 0, 0, flags);
        let fg = GetForegroundWindow();
        if fg == target && !IsIconic(target).as_bool() {
            return;
        }
        if fg.is_invalid() || IsHungAppWindow(fg).as_bool() || IsHungAppWindow(target).as_bool() {
            return;
        }
        let current = GetCurrentThreadId();
        let owner = GetWindowThreadProcessId(fg, None);
        let attached =
            owner != 0 && owner != current && AttachThreadInput(current, owner, true).as_bool();
        let accepted = SetForegroundWindow(target).as_bool();
        if attached {
            let _ = AttachThreadInput(current, owner, false);
        }
        if !accepted && GetForegroundWindow() != target && !IsIconic(target).as_bool() {
            SwitchToThisWindow(target, true);
        }
    }
}

// Follow the asynchronous restore on the UI thread, keeping only the newest
// gesture. Never toggle twice and never chase a different foreground window.
#[derive(Clone, Copy)]
struct Pending {
    hwnd: isize,
    pid: u32,
    origin: isize,
    started: std::time::Instant,
}
thread_local! {
    static PENDING: std::cell::Cell<Option<Pending>>=const {std::cell::Cell::new(None)};
}
fn retry_valid(request: Pending, pid: u32, foreground: isize, elapsed: u128) -> bool {
    pid != 0
        && request.pid == pid
        && elapsed < 380
        && (foreground == request.origin || foreground == request.hwnd)
}

fn wait_for_restore(iconic: bool, elapsed: u128) -> bool {
    // A busy application can take several frames to process SC_RESTORE.
    // A second queued restore can undo its original maximized state.
    iconic || elapsed < 115
}

#[must_use]
pub fn restore_pending() -> bool {
    PENDING.get().is_some()
}

pub fn finish_restore() {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let Some(request) = PENDING.take() else {
        return;
    };
    let elapsed = request.started.elapsed().as_millis();
    let target = HWND(request.hwnd as _);
    // SAFETY: Verify that the original window still exists and belongs to its owner.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(target, Some(&mut pid));
        let fg = GetForegroundWindow();
        if !retry_valid(request, pid, fg.0 as isize, elapsed) {
            return;
        }
        let iconic = IsIconic(target).as_bool();
        if fg == target && !iconic {
            return;
        }
        if wait_for_restore(iconic, elapsed) {
            PENDING.set(Some(request));
            return;
        }
        focus_from_dock(resolve_target_hwnd(target));
    }
}
pub fn activate_or_toggle_window(window_id: WindowId) {
    PENDING.set(None);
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
            let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
        } else {
            bring_window_to_foreground(hwnd);
        }
    }
}

pub fn activate_window(window_id: WindowId) {
    PENDING.set(None);
    let hwnd = HWND(window_id.0 as *mut std::ffi::c_void);
    // SAFETY: Restoring (if minimized) and focusing a previously enumerated top-level HWND.
    unsafe {
        bring_window_to_foreground(hwnd);
    }
}

pub fn activate_or_toggle_app(window_id: WindowId, exe_path: &str) -> bool {
    let hwnd = HWND(window_id.0 as *mut std::ffi::c_void);
    let mut pid = 0;
    // SAFETY: revalidate the cached handle before acting on a user gesture.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid))
    };
    if pid != 0
        && crate::uipi_access::query_process_image_path(pid)
            .is_some_and(|p| p.to_lowercase() == exe_path.to_lowercase())
    {
        activate_or_toggle_window(window_id);
        return true;
    }
    let live = crate::window_tracker::enumerate_windows_for_exe(exe_path);
    if let Some(entry) = live.iter().find(|e| !e.minimized).or_else(|| live.first()) {
        activate_or_toggle_window(entry.id);
        return true;
    }
    false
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

#[cfg(test)]
mod restore_tests {
    use super::*;
    #[test]
    fn slow_restore_is_never_reissued_while_the_owner_is_still_minimized() {
        assert!(wait_for_restore(true, 115));
        assert!(wait_for_restore(true, 375));
        assert!(wait_for_restore(false, 20));
        assert!(!wait_for_restore(false, 190));
    }

    #[test]
    fn pending_restore_does_not_steal_focus_or_follow_recycled_handles() {
        let p = Pending {
            hwnd: 42,
            pid: 7,
            origin: 22,
            started: std::time::Instant::now(),
        };
        assert!(retry_valid(p, 7, 22, 127));
        assert!(retry_valid(p, 7, 42, 150));
        assert!(!retry_valid(p, 7, 33, 145));
        assert!(!retry_valid(p, 8, 22, 130));
        assert!(!retry_valid(p, 7, 22, 450));
    }
}
