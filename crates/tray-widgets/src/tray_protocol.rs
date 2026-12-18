use std::path::Path;
use win_platform::icons::extract_app_icon;
use win_platform::icons::hicon_extract::extract_hicon_rgba;
use win_platform::uipi_access::query_process_image_path;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow};

pub const SHELL_TRAY_SIGNATURE: u32 = 0x3475_3423;
pub const NIM_ADD: u32 = 0;
pub const NIM_MODIFY: u32 = 1;
pub const NIM_DELETE: u32 = 2;
pub const NIM_SETVERSION: u32 = 4;

pub const NIF_MESSAGE: u32 = 0x0000_0001;
pub const NIF_ICON: u32 = 0x0000_0002;
pub const NIF_TIP: u32 = 0x0000_0004;
pub const NIF_STATE: u32 = 0x0000_0008;
pub const NIS_HIDDEN: u32 = 0x0000_0001;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShellTrayDataHeader {
    pub signature: u32,
    pub dw_message: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NotifyIconData32 {
    pub cb_size: u32,
    pub hwnd: u32,
    pub uid: u32,
    pub u_flags: u32,
    pub u_callback_message: u32,
    pub h_icon: u32,
    pub sz_tip: [u16; 128],
    pub dw_state: u32,
    pub dw_state_mask: u32,
    pub sz_info: [u16; 256],
    pub u_version: u32,
    pub sz_info_title: [u16; 64],
    pub dw_info_flags: u32,
    pub guid_item: [u8; 16],
    pub h_balloon_icon: u32,
}

impl Default for NotifyIconData32 {
    fn default() -> Self {
        // SAFETY: All fields are plain integers or fixed integer arrays; zero is valid.
        unsafe { std::mem::zeroed() }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PreparedTrayAssets {
    pub exe_path: String,
    pub process_name: String,
    pub icon_rgba: Option<(u32, u32, Vec<u8>)>,
}

#[derive(Debug, Clone)]
pub struct TrayIconEntry {
    pub key: String,
    pub hwnd_raw: isize,
    pub uid: u32,
    pub callback_msg: u32,
    pub version: u32,
    pub tooltip: String,
    pub exe_path: String,
    pub process_name: String,
    pub icon_revision: u64,
    pub icon_rgba: Option<(u32, u32, Vec<u8>)>,
    pub hidden: bool,
}

#[must_use]
pub fn prepare_notify_assets(dw_message: u32, nid: &NotifyIconData32) -> PreparedTrayAssets {
    if !matches!(dw_message, NIM_ADD | NIM_MODIFY) {
        return PreparedTrayAssets::default();
    }
    let hwnd_raw = (nid.hwnd as i32) as isize;
    let (exe_path, process_name) = resolve_tray_process(hwnd_raw);
    let mut icon_rgba = None;
    if (nid.u_flags & NIF_ICON) != 0 && nid.h_icon != 0 {
        let hicon_raw = (nid.h_icon as i32) as isize;
        icon_rgba =
            extract_hicon_rgba(hicon_raw, 32).map(|ic| (ic.width, ic.height, ic.pixels_rgba));
    }
    if icon_rgba.is_none() && dw_message == NIM_ADD && !exe_path.is_empty() {
        icon_rgba = extract_app_icon(&exe_path, 32).map(|ic| (ic.width, ic.height, ic.pixels_rgba));
    }
    PreparedTrayAssets {
        exe_path,
        process_name,
        icon_rgba,
    }
}

pub struct TrayStore {
    entries: Vec<TrayIconEntry>,
    revision: u64,
}

impl TrayStore {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
            revision: 0,
        }
    }

    pub fn apply_notify_message(
        &mut self,
        dw_message: u32,
        nid: &NotifyIconData32,
        assets: PreparedTrayAssets,
    ) {
        let hwnd_raw = (nid.hwnd as i32) as isize;
        let key = make_tray_key(hwnd_raw, nid);

        match dw_message {
            NIM_DELETE => {
                self.entries.retain(|e| e.key != key);
            }
            NIM_SETVERSION => {
                if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
                    entry.version = nid.u_version;
                }
            }
            NIM_ADD | NIM_MODIFY => {
                if let Some(existing) = self.entries.iter_mut().find(|e| e.key == key) {
                    merge_entry(existing, nid, assets, &mut self.revision);
                } else {
                    let mut entry = TrayIconEntry {
                        key,
                        hwnd_raw,
                        uid: nid.uid,
                        callback_msg: 0,
                        version: 0,
                        tooltip: String::new(),
                        exe_path: assets.exe_path.clone(),
                        process_name: assets.process_name.clone(),
                        icon_revision: 0,
                        icon_rgba: None,
                        hidden: false,
                    };
                    merge_entry(&mut entry, nid, assets, &mut self.revision);
                    self.entries.push(entry);
                }
            }
            _ => {}
        }
    }

    pub fn prune_dead_windows(&mut self) {
        self.entries.retain(|entry| {
            if entry.hwnd_raw == 0 {
                return false;
            }
            let hwnd = HWND(entry.hwnd_raw as *mut core::ffi::c_void);
            // SAFETY: Validating whether a tracked Win32 window handle still exists.
            unsafe { IsWindow(hwnd).as_bool() }
        });
    }

    #[must_use]
    pub fn visible_snapshot(&self) -> Vec<TrayIconEntry> {
        self.entries.iter().filter(|e| !e.hidden).cloned().collect()
    }

    #[must_use]
    pub fn visible_count(&self) -> usize {
        self.entries.iter().filter(|e| !e.hidden).count()
    }
}

impl Default for TrayStore {
    fn default() -> Self {
        Self::new()
    }
}

fn make_tray_key(hwnd_raw: isize, nid: &NotifyIconData32) -> String {
    if hwnd_raw != 0 {
        format!("{hwnd_raw:x}:{}", nid.uid)
    } else {
        format!("guid:{:02x?}:{}", nid.guid_item, nid.uid)
    }
}

fn merge_entry(
    entry: &mut TrayIconEntry,
    nid: &NotifyIconData32,
    assets: PreparedTrayAssets,
    revision: &mut u64,
) {
    if entry.exe_path.is_empty() && !assets.exe_path.is_empty() {
        entry.exe_path = assets.exe_path;
    }
    if entry.process_name.is_empty() && !assets.process_name.is_empty() {
        entry.process_name = assets.process_name;
    }
    if (nid.u_flags & NIF_MESSAGE) != 0 {
        entry.callback_msg = nid.u_callback_message;
    }
    if (nid.u_flags & NIF_TIP) != 0 {
        let tip = decode_utf16_z(&nid.sz_tip);
        if !tip.is_empty() {
            entry.tooltip = tip;
        }
    }
    if (nid.u_flags & NIF_STATE) != 0 && (nid.dw_state_mask & NIS_HIDDEN) != 0 {
        entry.hidden = (nid.dw_state & NIS_HIDDEN) != 0;
    }
    if let Some(rgba) = assets.icon_rgba {
        *revision += 1;
        entry.icon_revision = *revision;
        entry.icon_rgba = Some(rgba);
    }
}

fn decode_utf16_z(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end]).trim().to_owned()
}

fn resolve_tray_process(hwnd_raw: isize) -> (String, String) {
    if hwnd_raw == 0 {
        return (String::new(), String::new());
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let mut pid = 0_u32;
    // SAFETY: Querying process owner of tray icon HWND.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let exe_path = if pid != 0 {
        query_process_image_path(pid).unwrap_or_default()
    } else {
        String::new()
    };
    let process_name = Path::new(&exe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_owned();
    (exe_path, process_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_icon_data32_matches_wire_size() {
        assert_eq!(std::mem::size_of::<ShellTrayDataHeader>(), 8);
        assert_eq!(std::mem::size_of::<NotifyIconData32>(), 956);
    }

    #[test]
    fn apply_add_modify_hide_and_delete() {
        let mut store = TrayStore::new();
        let mut nid = NotifyIconData32 {
            cb_size: 956,
            hwnd: 0x1234,
            uid: 7,
            u_flags: NIF_MESSAGE | NIF_TIP,
            u_callback_message: 0x8001,
            ..Default::default()
        };
        let tip: Vec<u16> = "Telegram".encode_utf16().collect();
        nid.sz_tip[..tip.len()].copy_from_slice(&tip);

        store.apply_notify_message(NIM_ADD, &nid, PreparedTrayAssets::default());
        assert_eq!(store.visible_count(), 1);
        assert_eq!(store.visible_snapshot()[0].tooltip, "Telegram");

        let mod_state = NotifyIconData32 {
            hwnd: 0x1234,
            uid: 7,
            u_flags: NIF_STATE,
            dw_state: NIS_HIDDEN,
            dw_state_mask: NIS_HIDDEN,
            ..Default::default()
        };
        store.apply_notify_message(NIM_MODIFY, &mod_state, PreparedTrayAssets::default());
        assert_eq!(store.visible_count(), 0);

        store.apply_notify_message(NIM_DELETE, &mod_state, PreparedTrayAssets::default());
        assert!(store.visible_snapshot().is_empty());
    }
}
