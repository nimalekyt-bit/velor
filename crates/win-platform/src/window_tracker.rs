use core_types::{AppItem, PhysicalRect, WindowId, WindowState};
use std::collections::BTreeMap;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_D,
    VK_LWIN, VK_N, VK_S,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GWL_EXSTYLE, GetClassNameW,
    GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SW_MINIMIZE,
    SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow, SwitchToThisWindow, WM_CLOSE,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::core::{HSTRING, w};

use crate::uipi_access::query_process_image_path;
pub use crate::window_clamp::clamp_windows_to_work_area;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppWindowEntry {
    pub id: WindowId,
    pub title: String,
    pub minimized: bool,
}

fn collect_raw_windows() -> Vec<(HWND, String, String, bool)> {
    let mut raw_windows: Vec<(HWND, String, String, bool)> = Vec::new();
    let ptr = (&raw mut raw_windows).cast::<std::ffi::c_void>();
    // SAFETY: EnumWindows calls enum_proc synchronously with valid pointer to raw_windows.
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(ptr as isize));
    }
    raw_windows
}

#[must_use]
pub fn enumerate_real_windows() -> Vec<AppItem> {
    enumerate_real_windows_in_bounds(None)
}

#[must_use]
pub fn enumerate_real_windows_in_bounds(filter_bounds: Option<PhysicalRect>) -> Vec<AppItem> {
    enumerate_real_windows_filtered(filter_bounds, false)
}

#[must_use]
pub fn enumerate_real_windows_filtered(
    filter_bounds: Option<PhysicalRect>,
    current_desktop_only: bool,
) -> Vec<AppItem> {
    let raw_windows = collect_raw_windows();

    let fg = unsafe { GetForegroundWindow() };
    let mut grouped: BTreeMap<String, AppItem> = BTreeMap::new();

    for (hwnd, title, exe_path, is_minimized) in raw_windows {
        if current_desktop_only
            && crate::virtual_desktop::is_window_on_current_desktop(hwnd) == Some(false)
        {
            continue;
        }
        if let Some(mon_rect) = filter_bounds {
            let mut wr = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut wr).is_ok() } {
                let cx = (wr.left + wr.right) / 2;
                let cy = (wr.top + wr.bottom) / 2;
                if cx < mon_rect.left
                    || cx > mon_rect.right
                    || cy < mon_rect.top
                    || cy > mon_rect.bottom
                {
                    continue;
                }
            }
        }
        let key = exe_path.to_lowercase();
        let state = if hwnd == fg {
            WindowState::Focused
        } else if is_minimized {
            WindowState::Minimized
        } else {
            WindowState::Normal
        };

        grouped
            .entry(key.clone())
            .and_modify(|item| {
                item.window_count += 1;
                if state == WindowState::Focused {
                    item.state = WindowState::Focused;
                    item.primary_hwnd = Some(WindowId(hwnd.0 as isize));
                }
            })
            .or_insert_with(|| AppItem {
                id: key,
                title,
                exe_path,
                aumid: None,
                pinned: false,
                primary_hwnd: Some(WindowId(hwnd.0 as isize)),
                window_count: 1,
                state,
                badge_count: 0,
            });
    }

    grouped.into_values().collect()
}

unsafe fn bring_window_to_foreground(hwnd: HWND) {
    unsafe {
        let _ = AllowSetForegroundWindow(u32::MAX);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let cur_tid = GetCurrentThreadId();
        let fg = GetForegroundWindow();
        let fg_tid = if fg.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let target_tid = GetWindowThreadProcessId(hwnd, None);
        let attached_fg =
            fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
        let attached_target = target_tid != 0
            && target_tid != cur_tid
            && target_tid != fg_tid
            && AttachThreadInput(cur_tid, target_tid, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        if !SetForegroundWindow(hwnd).as_bool() {
            SwitchToThisWindow(hwnd, true);
        }
        if attached_target {
            let _ = AttachThreadInput(cur_tid, target_tid, false);
        }
        if attached_fg {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
    }
}

pub fn activate_or_toggle_window(window_id: WindowId) {
    let hwnd = HWND(window_id.0 as *mut std::ffi::c_void);
    // SAFETY: Activating or toggling a previously enumerated top-level HWND.
    unsafe {
        if !IsIconic(hwnd).as_bool() && GetForegroundWindow() == hwnd {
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

#[must_use]
pub fn enumerate_windows_for_exe(exe_path: &str) -> Vec<AppWindowEntry> {
    let target = exe_path.to_lowercase();
    collect_raw_windows()
        .into_iter()
        .filter(|(_, _, exe, _)| exe.to_lowercase() == target)
        .take(4)
        .map(|(hwnd, title, _, minimized)| AppWindowEntry {
            id: WindowId(hwnd.0 as isize),
            title,
            minimized,
        })
        .collect()
}

pub fn launch_app(exe_path: &str) -> bool {
    let lower = exe_path.to_lowercase();
    if lower.ends_with(".exe") {
        std::process::Command::new(exe_path).spawn().is_ok()
    } else {
        launch_path(exe_path)
    }
}

pub fn launch_path(path: &str) -> bool {
    let target = HSTRING::from(path);
    // SAFETY: Invoking ShellExecuteW open verb on user-selected file, shortcut, or folder.
    let res = unsafe { ShellExecuteW(None, w!("open"), &target, None, None, SW_SHOWNORMAL) };
    (res.0 as isize) > 32
}

pub fn open_file_location(exe_path: &str) {
    let _ = std::process::Command::new("explorer.exe")
        .arg(format!("/select,{exe_path}"))
        .spawn();
}

pub fn close_window(window_id: WindowId) {
    let hwnd = HWND(window_id.0 as *mut std::ffi::c_void);
    // SAFETY: Posting WM_CLOSE asynchronously to top-level window.
    unsafe {
        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

#[must_use]
pub fn active_foreground_app_name() -> Option<String> {
    // SAFETY: Inspecting current foreground window class and executable stem.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let mut cls = [0_u16; 64];
        let cls_len = GetClassNameW(hwnd, &mut cls);
        if cls_len > 0 {
            let cname = String::from_utf16_lossy(&cls[..cls_len as usize]);
            if matches!(
                cname.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return None;
            }
        }
        let mut pid = 0_u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let exe = query_process_image_path(pid)?;
        let stem = std::path::Path::new(&exe).file_stem()?.to_str()?;
        let mut chars = stem.chars();
        let first = chars.next()?;
        let formatted = first.to_uppercase().collect::<String>() + chars.as_str();
        Some(formatted)
    }
}

fn send_key_combo(keys: &[VIRTUAL_KEY]) {
    let mut inputs = Vec::with_capacity(keys.len() * 2);
    for &vk in keys {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    ..Default::default()
                },
            },
        });
    }
    for &vk in keys.iter().rev() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        });
    }
    // SAFETY: Sending standard keyboard virtual key events via SendInput.
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn open_start_menu() {
    send_key_combo(&[VK_LWIN]);
}

pub fn open_windows_search() {
    send_key_combo(&[VK_LWIN, VK_S]);
}

pub fn open_notification_center() {
    send_key_combo(&[VK_LWIN, VK_N]);
}

pub fn open_windows_settings() {
    let _ = std::process::Command::new("explorer.exe")
        .arg("ms-settings:")
        .spawn();
}

pub fn open_task_manager() {
    let _ = std::process::Command::new("taskmgr.exe").spawn();
}

pub fn minimize_all_windows() {
    send_key_combo(&[VK_LWIN, VK_D]);
}

pub fn open_explorer() {
    let _ = std::process::Command::new("explorer.exe").spawn();
}

pub fn open_terminal() {
    if std::process::Command::new("wt.exe").spawn().is_err() {
        let _ = std::process::Command::new("powershell.exe").spawn();
    }
}

#[must_use]
pub fn cursor_screen_pos() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    // SAFETY: Valid mutable POINT passed to Win32 GetCursorPos.
    if unsafe { GetCursorPos(&mut pt).is_ok() } {
        Some((pt.x, pt.y))
    } else {
        None
    }
}

#[must_use]
pub fn is_foreground_overlapping_rect(
    rect_px: (i32, i32, i32, i32),
    ignore_hwnds: &[isize],
) -> bool {
    // SAFETY: Inspecting foreground HWND class and bounds using safe Win32 getters.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || ignore_hwnds.contains(&(fg.0 as isize)) {
            return false;
        }
        if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        let mut cls_buf = [0_u16; 64];
        let cls_len = GetClassNameW(fg, &mut cls_buf) as usize;
        let cls = String::from_utf16_lossy(&cls_buf[..cls_len]);
        if matches!(
            cls.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        let mut wr = RECT::default();
        let ok = DwmGetWindowAttribute(
            fg,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut wr).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
            || GetWindowRect(fg, &mut wr).is_ok();
        if !ok {
            return false;
        }
        let (rl, rt, rr, rb) = rect_px;
        wr.left < rr && wr.right > rl && wr.top < rb && wr.bottom > rt
    }
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = unsafe { &mut *(lparam.0 as *mut Vec<(HWND, String, String, bool)>) };

    let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
    if !visible {
        return BOOL(1);
    }

    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 && (ex_style & WS_EX_APPWINDOW.0) == 0 {
        return BOOL(1);
    }

    let mut cloaked = 0_u32;
    let cloaked_ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
    };
    if cloaked_ok && cloaked != 0 {
        return BOOL(1);
    }

    let title_len = unsafe { GetWindowTextLengthW(hwnd) };
    if title_len <= 0 {
        return BOOL(1);
    }

    let mut buf = vec![0_u16; (title_len + 1) as usize];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if copied <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&buf[..copied as usize]);

    let mut pid = 0_u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == std::process::id() {
        return BOOL(1);
    }

    let Some(exe_path) = query_process_image_path(pid) else {
        return BOOL(1);
    };
    let is_minimized = unsafe { IsIconic(hwnd).as_bool() };
    list.push((hwnd, title, exe_path, is_minimized));
    BOOL(1)
}

#[must_use]
pub fn foreground_process_name() -> Option<String> {
    // SAFETY: Reading PID of the current foreground window and resolving its executable name.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let mut pid = 0_u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let exe = query_process_image_path(pid)?;
        std::path::Path::new(&exe)
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_lowercase)
    }
}

#[must_use]
pub fn poll_global_mouse_and_fg() -> (bool, (i32, i32), isize, u32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    };
    // SAFETY: Non-blocking global cursor, button state, and foreground HWND/PID poll.
    unsafe {
        let down = GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0
            || GetAsyncKeyState(i32::from(VK_RBUTTON.0)) < 0
            || GetAsyncKeyState(i32::from(VK_MBUTTON.0)) < 0;
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let fg = GetForegroundWindow();
        let mut pid = 0_u32;
        if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, Some(&mut pid));
        }
        (down, (pt.x, pt.y), fg.0 as isize, pid)
    }
}
