use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_CHECKED, MF_GRAYED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, PostMessageW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_NULL,
};
use windows::core::PCWSTR;

#[derive(Debug, Clone)]
pub enum ContextMenuItem {
    Action {
        id: u32,
        label: String,
        checked: bool,
        enabled: bool,
    },
    Separator,
    Submenu {
        label: String,
        items: Vec<ContextMenuItem>,
    },
}

pub fn show_popup_menu(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    items: &[ContextMenuItem],
) -> Option<u32> {
    if items.is_empty() {
        return None;
    }
    // SAFETY: Creating, populating, tracking, and destroying a Win32 popup HMENU on UI thread.
    unsafe {
        let Ok(root) = CreatePopupMenu() else {
            return None;
        };
        populate_menu(root, items);
        let _ = SetForegroundWindow(hwnd);
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY;
        let cmd = TrackPopupMenuEx(root, flags.0, screen_x, screen_y, hwnd, None);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(root);
        u32::try_from(cmd.0).ok().filter(|&id| id > 0)
    }
}

unsafe fn populate_menu(menu: HMENU, items: &[ContextMenuItem]) {
    for item in items {
        match item {
            ContextMenuItem::Separator => {
                let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
            }
            ContextMenuItem::Action {
                id,
                label,
                checked,
                enabled,
            } => {
                let mut flags = MF_STRING;
                if *checked {
                    flags |= MF_CHECKED;
                }
                if !*enabled {
                    flags |= MF_GRAYED;
                }
                let wide = to_wide(label);
                let _ = unsafe { AppendMenuW(menu, flags, *id as usize, PCWSTR(wide.as_ptr())) };
            }
            ContextMenuItem::Submenu { label, items: sub } => {
                if let Ok(sub_menu) = unsafe { CreatePopupMenu() } {
                    unsafe { populate_menu(sub_menu, sub) };
                    let wide = to_wide(label);
                    let _ = unsafe {
                        AppendMenuW(menu, MF_POPUP, sub_menu.0 as usize, PCWSTR(wide.as_ptr()))
                    };
                }
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(Some(0))
        .collect()
}
