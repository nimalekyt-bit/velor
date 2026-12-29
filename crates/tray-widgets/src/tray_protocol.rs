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
pub const NIF_GUID: u32 = 0x0000_0020;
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
            extract_hicon_rgba(hicon_raw, 64).map(|ic| (ic.width, ic.height, ic.pixels_rgba));
    }
    if icon_rgba.is_none()
        && (dw_message == NIM_ADD || (nid.u_flags & NIF_ICON) != 0)
        && !exe_path.is_empty()
    {
        icon_rgba = extract_app_icon(&exe_path, 64).map(|ic| (ic.width, ic.height, ic.pixels_rgba));
    }
    PreparedTrayAssets {
        exe_path,
        process_name,
        icon_rgba,
    }
}

pub struct TrayStore {
    entries: Vec<TrayIconEntry>,
    order: Vec<String>,
    revision: u64,
}

impl TrayStore {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
            order: Vec::new(),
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
                // A delayed DELETE from a previous callback window must not
                // remove a new registration of the same GUID.
                self.entries
                    .retain(|e| e.key != key || (hwnd_raw != 0 && e.hwnd_raw != hwnd_raw));
            }
            NIM_SETVERSION => {
                if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
                    entry.version = nid.u_version;
                }
            }
            NIM_ADD | NIM_MODIFY => {
                if let Some(existing) = self.entries.iter_mut().find(|e| e.key == key) {
                    // A new ADD supersedes the old registration, including hidden
                    // state and callback version. GUIDs can survive a window restart.
                    if dw_message == NIM_ADD {
                        existing.hidden = false;
                        existing.version = 0;
                        existing.callback_msg = 0;
                        existing.tooltip.clear();
                    }
                    if hwnd_raw != 0 && existing.hwnd_raw != hwnd_raw {
                        existing.hwnd_raw = hwnd_raw;
                        existing.callback_msg = 0;
                        existing.version = 0;
                        existing.exe_path.clear();
                        existing.process_name.clear();
                        // Keep the last valid image until the replacement arrives.
                        // The GUID is the same even when the host window changes.
                    }
                    if hwnd_raw != 0 {
                        existing.uid = nid.uid;
                    }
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
                    self.remember(&entry.key);
                    let rank =
                        |k: &str| self.order.iter().position(|x| x == k).unwrap_or(usize::MAX);
                    let index = self
                        .entries
                        .partition_point(|e| rank(&e.key) < rank(&entry.key));
                    self.entries.insert(index, entry);
                }
            }
            _ => {}
        }
    }

    fn remember(&mut self, key: &str) {
        if self.order.iter().any(|k| k == key) {
            return;
        }
        if self.order.len() >= self.entries.len() + 128 {
            self.order
                .retain(|k| self.entries.iter().any(|e| e.key == *k));
        }
        self.order.push(key.to_owned());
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
    // NIF_GUID switches the identity from (HWND,uID) to guidItem.
    // Multiple shell extensions can own the same callback window and uID.
    if nid.u_flags & NIF_GUID != 0 && nid.guid_item != [0; 16] {
        format!("guid:{:032x}", u128::from_le_bytes(nid.guid_item))
    } else {
        format!("{hwnd_raw:x}:{}", nid.uid)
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
        entry.tooltip = decode_utf16_z(&nid.sz_tip);
    }
    if (nid.u_flags & NIF_STATE) != 0 && (nid.dw_state_mask & NIS_HIDDEN) != 0 {
        entry.hidden = (nid.dw_state & NIS_HIDDEN) != 0;
    }
    if let Some(rgba) = assets.icon_rgba
        && rgba.2.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0)
        && entry.icon_rgba.as_ref() != Some(&rgba)
    {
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
    fn readding_icons_in_reverse_keeps_original_order() {
        let mut store = TrayStore::new();
        let mut notify = |op, uid| {
            store.apply_notify_message(
                op,
                &NotifyIconData32 {
                    hwnd: 42,
                    uid,
                    ..Default::default()
                },
                PreparedTrayAssets::default(),
            )
        };
        for uid in 1..=4 {
            notify(NIM_ADD, uid);
        }
        for uid in [2, 1] {
            notify(NIM_DELETE, uid);
            notify(NIM_ADD, uid);
        }
        assert_eq!(
            store
                .visible_snapshot()
                .iter()
                .map(|e| e.uid)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
    }
    #[test]
    fn late_delete_does_not_remove_replacement() {
        let mut store = TrayStore::new();
        let old = NotifyIconData32 {
            hwnd: 4,
            uid: 7,
            u_flags: NIF_GUID,
            guid_item: [8; 16],
            ..Default::default()
        };
        let new = NotifyIconData32 { hwnd: 5, ..old };
        store.apply_notify_message(
            NIM_ADD,
            &old,
            PreparedTrayAssets {
                icon_rgba: Some((1, 1, vec![255; 4])),
                ..Default::default()
            },
        );
        store.apply_notify_message(NIM_ADD, &new, PreparedTrayAssets::default());
        store.apply_notify_message(NIM_DELETE, &old, PreparedTrayAssets::default());
        let items = store.visible_snapshot();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].hwnd_raw, 5);
        assert!(items[0].icon_rgba.is_some());
        store.apply_notify_message(NIM_DELETE, &new, PreparedTrayAssets::default());
        assert_eq!(store.visible_count(), 0);
    }
    #[test]
    fn distinct_guid_icons_can_share_owner_and_numeric_id() {
        let mut store = TrayStore::new();
        let mut nid = NotifyIconData32 {
            hwnd: 5,
            uid: 0,
            u_flags: NIF_GUID | NIF_MESSAGE,
            u_callback_message: 0x8001,
            ..Default::default()
        };
        for i in 1..=3 {
            nid.guid_item = [i; 16];
            store.apply_notify_message(NIM_ADD, &nid, PreparedTrayAssets::default());
        }
        assert_eq!(store.visible_count(), 3);
        nid.hwnd = 9;
        nid.uid = 17;
        nid.u_callback_message = 0x8123;
        store.apply_notify_message(NIM_ADD, &nid, PreparedTrayAssets::default());
        assert_eq!(store.visible_count(), 3);
        let moved = &store.visible_snapshot()[2];
        assert_eq!(
            (moved.hwnd_raw, moved.uid, moved.callback_msg),
            (9, 17, 0x8123)
        );
        nid.hwnd = 0;
        nid.uid = 0;
        store.apply_notify_message(NIM_DELETE, &nid, PreparedTrayAssets::default());
        assert_eq!(store.visible_count(), 2);
    }

    #[test]
    fn re_registered_icons_return_and_same_pixels_do_not_trigger_uploads() {
        let mut store = TrayStore::new();
        let mut nid = NotifyIconData32 {
            hwnd: 5,
            uid: 7,
            u_flags: NIF_STATE,
            dw_state: NIS_HIDDEN,
            dw_state_mask: NIS_HIDDEN,
            ..Default::default()
        };
        let icon = PreparedTrayAssets {
            icon_rgba: Some((1, 1, vec![120, 30, 40, 255])),
            ..Default::default()
        };
        store.apply_notify_message(NIM_ADD, &nid, icon.clone());
        assert_eq!(store.visible_count(), 0);
        nid.u_flags = NIF_ICON;
        store.apply_notify_message(NIM_ADD, &nid, icon.clone());
        let entry = &store.visible_snapshot()[0];
        assert_eq!(entry.icon_revision, 1);
        store.apply_notify_message(NIM_MODIFY, &nid, icon);
        store.apply_notify_message(
            NIM_MODIFY,
            &nid,
            PreparedTrayAssets {
                icon_rgba: Some((1, 1, vec![0; 4])),
                ..Default::default()
            },
        );
        assert_eq!(store.visible_snapshot()[0].icon_revision, 1);
    }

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
