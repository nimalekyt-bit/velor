use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, IsWindowVisible, PostMessageW, WM_COMMAND,
};
use windows::core::w;

#[must_use]
fn find_shell_def_view() -> Option<HWND> {
    // SAFETY: Standard top-level shell window hierarchy search (Progman -> SHELLDLL_DefView -> WorkerW).
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), None)
            && !progman.is_invalid()
            && let Ok(def) = FindWindowExW(progman, None, w!("SHELLDLL_DefView"), None)
            && !def.is_invalid()
        {
            return Some(def);
        }
        let mut found = HWND::default();
        let ptr = (&raw mut found).cast::<std::ffi::c_void>();
        let _ = EnumWindows(Some(workerw_enum_proc), LPARAM(ptr as isize));
        (!found.is_invalid()).then_some(found)
    }
}

unsafe extern "system" fn workerw_enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = unsafe { &mut *(lparam.0 as *mut HWND) };
    // SAFETY: Querying WorkerW child SHELLDLL_DefView synchronously during EnumWindows.
    unsafe {
        if let Ok(def) = FindWindowExW(hwnd, None, w!("SHELLDLL_DefView"), None)
            && !def.is_invalid()
        {
            *out = def;
            return BOOL(0);
        }
    }
    BOOL(1)
}

#[must_use]
pub fn are_desktop_icons_visible() -> bool {
    let Some(def) = find_shell_def_view() else {
        return true;
    };
    // SAFETY: Querying SysListView32 child visibility of SHELLDLL_DefView.
    unsafe {
        FindWindowExW(def, None, w!("SysListView32"), None)
            .map(|lv| !lv.is_invalid() && IsWindowVisible(lv).as_bool())
            .unwrap_or(true)
    }
}

pub fn toggle_desktop_icons() -> bool {
    let Some(def) = find_shell_def_view() else {
        return false;
    };
    // SAFETY: Explorer SHELLDLL_DefView toggle desktop icons command ID (0x7402).
    unsafe { PostMessageW(def, WM_COMMAND, WPARAM(0x7402), LPARAM(0)).is_ok() }
}
