use core_types::{AppItem, PhysicalRect, WindowId};
mod apps_folder;
pub mod presentation;
mod snapshot;
pub use apps_folder::packaged_apps;
pub use snapshot::{TrackedWindow, WindowSnapshot, activate_if_current, snapshot_windows};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_D,
    VK_LWIN, VK_N, VK_S,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, PostMessageW, SW_SHOWNORMAL,
    WM_CLOSE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::core::{HSTRING, w};

use crate::uipi_access::query_process_image_path;
pub use crate::window_activate::{
    activate_or_toggle_app, activate_or_toggle_window, activate_window, cycle_app_windows,
};
pub use crate::window_clamp::clamp_windows_to_work_area;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppWindowEntry {
    pub id: WindowId,
    pub title: String,
    pub minimized: bool,
}

fn collect_raw_windows() -> Vec<TrackedWindow> {
    let mut raw_windows: Vec<TrackedWindow> = Vec::new();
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
    snapshot_windows(filter_bounds, current_desktop_only).apps
}

#[must_use]
pub fn enumerate_windows_for_exe(exe_path: &str) -> Vec<AppWindowEntry> {
    let target = exe_path.to_lowercase();
    collect_raw_windows()
        .into_iter()
        .filter(|w| w.exe_path.to_lowercase() == target)
        .map(|w| AppWindowEntry {
            id: w.id,
            title: w.title,
            minimized: w.state == core_types::WindowState::Minimized,
        })
        .collect()
}

pub fn launch_app(exe_path: &str) -> bool {
    let lower = exe_path.to_lowercase();
    if lower.ends_with(".exe") {
        let mut cmd = std::process::Command::new(exe_path);
        let path = std::path::Path::new(exe_path);
        if path.is_absolute()
            && let Some(parent) = path.parent()
        {
            cmd.current_dir(parent);
        }
        cmd.spawn().is_ok() || launch_path(exe_path)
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

/// Use the documented Windows switch gesture. Never release a modifier held
/// by the user, or combine the gesture with Shift (which would move a window).
pub fn switch_desktop(previous: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LEFT, VK_MENU, VK_RIGHT, VK_RWIN, VK_SHIFT,
    };
    // SAFETY: querying only physical modifier state on this desktop.
    if [VK_CONTROL, VK_LWIN, VK_RWIN, VK_SHIFT, VK_MENU]
        .into_iter()
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
    {
        return;
    }
    let arrow = if previous { VK_LEFT } else { VK_RIGHT };
    send_key_combo(&[VK_LWIN, VK_CONTROL, arrow]);
}

pub fn open_start_menu() {
    send_key_combo(&[VK_LWIN]);
}

pub fn open_windows_search() {
    send_key_combo(&[VK_LWIN, VK_S]);
}

pub fn open_quick_settings() {
    send_key_combo(&[VK_LWIN, windows::Win32::UI::Input::KeyboardAndMouse::VK_A]);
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
) -> Option<bool> {
    // No foreground or a transient overlay must preserve the prior hide state.
    // SAFETY: queries use the current foreground HWND and a local RECT.
    unsafe {
        let fg = GetForegroundWindow();
        if ignore_hwnds.contains(&(fg.0 as isize)) {
            return Some(false);
        }
        let probe = presentation::WindowProbe::read(fg)?;
        if matches!(probe.flags.class.as_str(), "Progman" | "WorkerW") {
            return Some(false);
        }
        if probe.transient() {
            return None;
        }
        let mut wr = RECT::default();
        let frame = if DwmGetWindowAttribute(
            fg,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut wr).cast(),
            size_of::<RECT>() as u32,
        )
        .is_ok()
        {
            (wr.left, wr.top, wr.right, wr.bottom)
        } else {
            let r = probe.window;
            (r.left, r.top, r.right, r.bottom)
        };
        let (rl, rt, rr, rb) = rect_px;
        Some(frame.0 < rr && frame.2 > rl && frame.1 < rb && frame.3 > rt)
    }
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = unsafe { &mut *(lparam.0 as *mut Vec<TrackedWindow>) };

    let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
    if !visible {
        return BOOL(1);
    }

    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    let is_app_win = (ex_style & WS_EX_APPWINDOW.0) != 0;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 && !is_app_win {
        return BOOL(1);
    }
    if !is_app_win && unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.0.is_null()) {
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
    if !is_minimized {
        let mut wr = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut wr).is_ok() }
            && ((wr.right - wr.left) < 16 || (wr.bottom - wr.top) < 16)
        {
            return BOOL(1);
        }
    }
    list.push(TrackedWindow {
        id: WindowId(hwnd.0 as isize),
        pid,
        title,
        exe_path,
        state: if is_minimized {
            core_types::WindowState::Minimized
        } else {
            core_types::WindowState::Normal
        },
    });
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

/// Test the visible dock rectangle, not the much larger host/tooltip surface.
/// Count background apps as well when the user is working on another display.
pub fn covered_by_app(rect: PhysicalRect) -> bool {
    struct Probe {
        rect: PhysicalRect,
        covered: bool,
    }
    unsafe extern "system" fn check(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: enumeration is synchronous. The caller owns Probe for the full call.
        unsafe {
            let probe = &mut *(data.0 as *mut Probe);
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() || pid == 0 {
                return BOOL(1);
            }
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_err() {
                return BOOL(1);
            }
            let b = probe.rect;
            let intersects = |r: &RECT| {
                r.left < b.right && r.top < b.bottom && r.right > b.left && r.bottom > b.top
            };
            if !intersects(&r) {
                return BOOL(1);
            }
            if presentation::WindowProbe::read(hwnd).is_none_or(|p| p.transient()) {
                return BOOL(1);
            }
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut r).cast(),
                size_of::<RECT>() as u32,
            );
            if !intersects(&r) {
                return BOOL(1);
            }
            probe.covered = true;
            BOOL(0)
        }
    }
    let mut probe = Probe {
        rect,
        covered: false,
    };
    // SAFETY: no reference escapes the synchronous EnumWindows callback.
    unsafe {
        let _ = EnumWindows(Some(check), LPARAM((&raw mut probe) as isize));
    }
    probe.covered
}

fn rect_covers_work(r: &RECT, b: PhysicalRect, area: i64) -> bool {
    let ix = (r.right.min(b.right) - r.left.max(b.left)).max(0) as i64;
    let iy = (r.bottom.min(b.bottom) - r.top.max(b.top)).max(0) as i64;
    ix * iy * 100 >= area * 95
}

/// Checks every monitor work area in one single `EnumWindows` pass, returning
/// `true` for each monitor covered >=95% by a visible non-cloaked maximized window.
#[must_use]
pub fn monitors_occluded(works: &[PhysicalRect]) -> Vec<bool> {
    if works.is_empty() {
        return Vec::new();
    }
    struct Probe<'a> {
        works: &'a [PhysicalRect],
        areas: Vec<i64>,
        occluded: Vec<bool>,
        remaining: usize,
    }
    unsafe extern "system" fn check(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: synchronous EnumWindows; Probe outlives every callback.
        unsafe {
            let probe = &mut *(data.0 as *mut Probe<'_>);
            if probe.remaining == 0 {
                return BOOL(0);
            }
            if !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || !IsZoomed(hwnd).as_bool()
            {
                return BOOL(1);
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() || pid == 0 {
                return BOOL(1);
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut r).cast(),
                size_of::<RECT>() as u32,
            )
            .is_err()
                && GetWindowRect(hwnd, &mut r).is_err()
            {
                return BOOL(1);
            }
            let hits = probe
                .works
                .iter()
                .enumerate()
                .any(|(i, &b)| !probe.occluded[i] && rect_covers_work(&r, b, probe.areas[i]));
            if !hits || presentation::WindowProbe::read(hwnd).is_none_or(|p| p.transient()) {
                return BOOL(1);
            }
            for (i, &b) in probe.works.iter().enumerate() {
                if !probe.occluded[i] && rect_covers_work(&r, b, probe.areas[i]) {
                    probe.occluded[i] = true;
                    probe.remaining -= 1;
                }
            }
            BOOL(i32::from(probe.remaining != 0))
        }
    }
    let areas = works
        .iter()
        .map(|w| (w.width().max(1) as i64) * (w.height().max(1) as i64))
        .collect();
    let mut probe = Probe {
        works,
        areas,
        occluded: vec![false; works.len()],
        remaining: works.len(),
    };
    // SAFETY: no reference escapes the synchronous EnumWindows callback.
    unsafe {
        let _ = EnumWindows(Some(check), LPARAM((&raw mut probe) as isize));
    }
    probe.occluded
}

/// Returns true when a visible, non-cloaked maximized application window covers
/// at least 95% of `work`, so live wallpapers underneath can pause cleanly.
pub fn monitor_occluded(work: PhysicalRect) -> bool {
    monitors_occluded(&[work]).first().copied().unwrap_or(false)
}

pub fn power_dialog() -> bool {
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{IShellDispatch, Shell};
    // SAFETY: the shell opens its own confirmation dialog. No action is pre-confirmed.
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = CoCreateInstance::<_, IShellDispatch>(&Shell, None, CLSCTX_ALL)
            .and_then(|shell| shell.ShutdownWindows())
            .is_ok();
        if initialized {
            CoUninitialize();
        }
        result
    }
}
pub fn lock_session() -> bool {
    // SAFETY: only called from the explicit Lock action on the interactive desktop.
    unsafe { windows::Win32::System::Shutdown::LockWorkStation().is_ok() }
}
