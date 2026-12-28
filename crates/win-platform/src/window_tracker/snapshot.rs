use core_types::{AppItem, PhysicalRect, WindowId, WindowState};
use std::collections::BTreeMap;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedWindow {
    pub id: WindowId,
    pub pid: u32,
    pub title: String,
    pub exe_path: String,
    pub state: WindowState,
}

pub struct WindowSnapshot {
    pub apps: Vec<AppItem>,
    pub windows: Vec<TrackedWindow>,
}

fn on_monitor(hwnd: HWND, bounds: PhysicalRect) -> bool {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: MonitorFromWindow uses the restore rect even for minimized windows.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return true;
        }
    }
    let rect = info.rcMonitor;
    rect.left == bounds.left
        && rect.top == bounds.top
        && rect.right == bounds.right
        && rect.bottom == bounds.bottom
}

#[must_use]
pub fn snapshot_windows(bounds: Option<PhysicalRect>, current_only: bool) -> WindowSnapshot {
    let mut windows = super::collect_raw_windows();
    let desktop = current_only.then(crate::virtual_desktop::DesktopFilter::new);
    windows.retain(|window| {
        let hwnd = HWND(window.id.0 as _);
        desktop.as_ref().and_then(|d| d.contains(hwnd)) != Some(false)
            && bounds.is_none_or(|b| on_monitor(hwnd, b))
    });
    // SAFETY: GetForegroundWindow only returns an opaque handle for comparison.
    let foreground = WindowId(unsafe { GetForegroundWindow() }.0 as isize);
    group(
        windows,
        foreground,
        &crate::win_event_hook::foreground_order(),
    )
}

fn group(mut windows: Vec<TrackedWindow>, foreground: WindowId, order: &[isize]) -> WindowSnapshot {
    for w in &mut windows {
        if w.id == foreground && w.state != WindowState::Minimized {
            w.state = WindowState::Focused;
        }
    }
    // Stable sort preserves the system Z-order for windows not yet in history.
    windows.sort_by_key(|w| {
        if w.state == WindowState::Focused {
            0
        } else {
            order
                .iter()
                .position(|&id| id == w.id.0)
                .map_or(usize::MAX, |idx| idx + 1)
        }
    });
    let mut groups: BTreeMap<String, AppItem> = BTreeMap::new();
    for w in &windows {
        let key = w.exe_path.to_lowercase();
        groups
            .entry(key.clone())
            .and_modify(|item| {
                item.window_count += 1;
                if item.state == WindowState::Minimized && w.state != WindowState::Minimized {
                    item.state = w.state;
                    item.title.clone_from(&w.title);
                    item.primary_hwnd = Some(w.id);
                }
            })
            .or_insert_with(|| AppItem {
                id: key,
                title: w.title.clone(),
                exe_path: w.exe_path.clone(),
                aumid: None,
                pinned: false,
                primary_hwnd: Some(w.id),
                window_count: 1,
                state: w.state,
                badge_count: 0,
            });
    }
    WindowSnapshot {
        apps: groups.into_values().collect(),
        windows,
    }
}

pub fn activate_if_current(id: WindowId, expected_pid: u32) -> bool {
    let mut pid = 0;
    // SAFETY: recheck HWND ownership immediately before using a cached search result.
    unsafe { GetWindowThreadProcessId(HWND(id.0 as _), Some(&mut pid)) };
    if pid == 0 || pid != expected_pid {
        return false;
    }
    super::activate_window(id);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_dock_group_keeps_ten_independent_targets_and_recent_order() {
        let windows = (1..=10)
            .map(|id| TrackedWindow {
                id: WindowId(id),
                pid: 42,
                exe_path: "browser.exe".into(),
                title: "Home".into(),
                state: if id == 9 {
                    WindowState::Minimized
                } else {
                    WindowState::Normal
                },
            })
            .collect();
        let snapshot = group(windows, WindowId(8), &[9, 10, 8]);
        assert_eq!(snapshot.apps.len(), 1);
        assert_eq!(snapshot.apps[0].window_count, 10);
        assert_eq!(snapshot.apps[0].primary_hwnd, Some(WindowId(8)));
        assert_eq!(snapshot.windows.len(), 10);
        assert_eq!(snapshot.windows[1].id, WindowId(9));
        assert_eq!(snapshot.windows[2].id, WindowId(10));
    }
}
