use core_types::{DockPosition, PhysicalRect};
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, HWND_BROADCAST, IsWindowVisible, SPI_GETWORKAREA, SPI_SETWORKAREA,
    SPIF_UPDATEINIFILE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SendNotifyMessageW,
    SystemParametersInfoW, WM_SETTINGCHANGE,
};

use crate::display_topology::enumerate_monitors;
use crate::taskbar_hider::{find_explorer_taskbar, find_secondary_taskbars};

pub struct AppBarRegistration {
    hwnd: HWND,
}

impl AppBarRegistration {
    pub fn register(hwnd: HWND, position: DockPosition, rect: PhysicalRect) -> Self {
        let rc = RECT {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        };
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uEdge: edge_for(position),
            rc,
            ..Default::default()
        };
        let h = rect.height().max(1);
        let w = rect.width().max(1);
        // SAFETY: Standard SHAppBarMessage registration, position query, and commitment.
        unsafe {
            SHAppBarMessage(ABM_NEW, &mut abd);
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            match position {
                DockPosition::Top => abd.rc.bottom = abd.rc.top + h,
                DockPosition::Bottom => abd.rc.top = abd.rc.bottom - h,
                DockPosition::Left => abd.rc.right = abd.rc.left + w,
                DockPosition::Right => abd.rc.left = abd.rc.right - w,
            }
            SHAppBarMessage(ABM_SETPOS, &mut abd);
        }
        Self { hwnd }
    }
}

impl Drop for AppBarRegistration {
    fn drop(&mut self) {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            ..Default::default()
        };
        // SAFETY: Standard SHAppBarMessage cleanup.
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
    }
}

const fn edge_for(pos: DockPosition) -> u32 {
    match pos {
        DockPosition::Bottom => ABE_BOTTOM,
        DockPosition::Top => ABE_TOP,
        DockPosition::Left => ABE_LEFT,
        DockPosition::Right => ABE_RIGHT,
    }
}

#[must_use]
pub fn get_primary_work_area() -> Option<PhysicalRect> {
    let mut rc = RECT::default();
    // SAFETY: Valid RECT pointer passed to SystemParametersInfoW(SPI_GETWORKAREA).
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut rc).cast()),
            Default::default(),
        )
        .is_ok()
    };
    ok.then_some(PhysicalRect {
        left: rc.left,
        top: rc.top,
        right: rc.right,
        bottom: rc.bottom,
    })
}

pub fn set_monitor_work_area(rect: PhysicalRect) -> bool {
    if crate::watchdog::revoked() {
        return false;
    }
    let mut rc = RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    };
    // SAFETY: Update win32k rcWork without blocking SPIF_SENDCHANGE, then broadcast asynchronously
    // so open and newly launched applications refresh their maximize bounds immediately.
    unsafe {
        let ok = SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some((&raw mut rc).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok();
        if ok {
            let _ = SendNotifyMessageW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(SPI_SETWORKAREA.0 as usize),
                LPARAM(0),
            );
        }
        ok
    }
}

pub fn set_primary_work_area(rect: PhysicalRect) -> bool {
    let mut rc = RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    };
    // SAFETY: Update rcWork without blocking SPIF_SENDCHANGE, then broadcast asynchronously.
    unsafe {
        let ok = SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some((&raw mut rc).cast()),
            SPIF_UPDATEINIFILE,
        )
        .is_ok();
        if ok {
            let _ = SendNotifyMessageW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(SPI_SETWORKAREA.0 as usize),
                LPARAM(0),
            );
        }
        ok
    }
}

fn subtract_taskbar_rect(work: &mut PhysicalRect, mon_bounds: PhysicalRect, tr: RECT) {
    let b = mon_bounds;
    if tr.left >= b.right || tr.right <= b.left || tr.top >= b.bottom || tr.bottom <= b.top {
        return;
    }
    if tr.bottom - tr.top > tr.right - tr.left {
        if tr.left + tr.right < b.left + b.right {
            work.left = tr.right.min(b.right);
        } else {
            work.right = tr.left.max(b.left);
        }
    } else if tr.top + tr.bottom < b.top + b.bottom {
        work.top = tr.bottom.min(b.bottom);
    } else {
        work.bottom = tr.top.max(b.top);
    }
}

pub fn restore_default_work_area() {
    if !crate::watchdog::revoked() {
        restore_work_areas(&[]);
    }
}

fn matches_monitor(saved: &core_types::MonitorInfo, current: &core_types::MonitorInfo) -> bool {
    saved.id == current.id
        && saved.device_name == current.device_name
        && saved.bounds == current.bounds
        && saved.dpi == current.dpi
        && saved.is_primary == current.is_primary
}

pub(crate) fn restore_work_areas(snapshot: &[core_types::MonitorInfo]) {
    let monitors = enumerate_monitors();
    let tray = find_explorer_taskbar();
    let mut tr = RECT::default();
    let tray_visible = tray.is_some_and(|hwnd| {
        // SAFETY: Querying restored Explorer taskbar visibility and bounds.
        unsafe { IsWindowVisible(hwnd).as_bool() && GetWindowRect(hwnd, &mut tr).is_ok() }
    });
    let sec_rects: Vec<RECT> = find_secondary_taskbars()
        .into_iter()
        .filter_map(|hwnd| {
            let mut sr = RECT::default();
            // SAFETY: Querying restored secondary taskbar visibility and bounds.
            let ok =
                unsafe { IsWindowVisible(hwnd).as_bool() && GetWindowRect(hwnd, &mut sr).is_ok() };
            ok.then_some(sr)
        })
        .collect();

    for mon in &monitors {
        if let Some(saved) = snapshot.iter().find(|s| matches_monitor(s, mon)) {
            if saved.work_area != mon.work_area {
                let _ = set_primary_work_area(saved.work_area);
            }
            continue;
        }
        let mut work = mon.bounds;
        if mon.is_primary && tray_visible {
            subtract_taskbar_rect(&mut work, mon.bounds, tr);
        } else if !mon.is_primary {
            let b = mon.bounds;
            if let Some(&sr) = sec_rects.iter().find(|sr| {
                sr.right > b.left && sr.left < b.right && sr.bottom > b.top && sr.top < b.bottom
            }) {
                subtract_taskbar_rect(&mut work, mon.bounds, sr);
            }
        }
        // An unresponsive Explorer cannot tell us the new width or height
        // of its taskbar. Do not overwrite rcWork with a guessed whole display.
        if (snapshot.is_empty() || work != mon.bounds) && work != mon.work_area {
            let _ = set_primary_work_area(work);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Saved {
    bounds: PhysicalRect,
    dpi: u32,
    original: PhysicalRect,
    applied: PhysicalRect,
}

#[derive(Debug, Default)]
pub struct WorkAreaReservation {
    originals: HashMap<u64, Saved>,
    active: Vec<(PhysicalRect, PhysicalRect)>,
}

fn target_area(
    bounds: PhysicalRect,
    original: PhysicalRect,
    replace: bool,
    top: i32,
    dock: Option<(DockPosition, i32)>,
) -> PhysicalRect {
    let mut target = if replace { bounds } else { original };
    target.top = target.top.max(bounds.top + top);
    if let Some((pos, px)) = dock {
        match pos {
            DockPosition::Bottom => target.bottom -= px,
            DockPosition::Top => target.top += px,
            DockPosition::Left => target.left += px,
            DockPosition::Right => target.right -= px,
        }
    }
    if target.width() < 200 || target.height() < 120 {
        original
    } else {
        target
    }
}

// Only a newly contracted region can require a one-time adjustment for
// already maximized windows. Explorer can restore rcWork transiently; that
// does not mean applications have to be resized a second time.
fn contracted(current: PhysicalRect, previous: Option<PhysicalRect>, target: PhysicalRect) -> bool {
    previous != Some(target)
        && (target.left > current.left
            || target.top > current.top
            || target.right < current.right
            || target.bottom < current.bottom)
}

impl WorkAreaReservation {
    pub fn sync_monitors(
        &mut self,
        top_bar_enabled: bool,
        multi_monitor_bars: bool,
        replace_taskbar: bool,
        dock_reserve: Option<(DockPosition, f32)>,
        multi_monitor_docks: bool,
        fullscreen_on: impl Fn(core_types::MonitorId) -> bool,
    ) -> (bool, bool) {
        let monitors = enumerate_monitors();
        if monitors.is_empty() {
            return (false, false);
        }
        // HMONITOR can be reused after a display or DPI change. Never write a
        // stale rectangle into another physical display on shutdown.
        self.originals.retain(|id, s| {
            monitors
                .iter()
                .any(|m| m.id.0 == *id && s.bounds == m.bounds && s.dpi == m.dpi)
        });
        let mut complete = true;
        let mut changed = false;
        self.active.clear();
        for mon in monitors {
            let prev = self.originals.get(&mon.id.0).copied();
            let mut original = prev.map_or(mon.work_area, |s| s.original);
            if !replace_taskbar && let Some(saved) = prev {
                // Respect another appbar moving on a different edge.
                if mon.work_area.left != saved.applied.left {
                    original.left = mon.work_area.left;
                }
                if mon.work_area.right != saved.applied.right {
                    original.right = mon.work_area.right;
                }
                if mon.work_area.top != saved.applied.top {
                    original.top = mon.work_area.top;
                }
                if mon.work_area.bottom != saved.applied.bottom {
                    original.bottom = mon.work_area.bottom;
                }
            }
            let scale = mon.scale_factor().factor();
            let top = if top_bar_enabled && (mon.is_primary || multi_monitor_bars) {
                (26. * scale).round() as i32
            } else {
                0
            };
            let dock = dock_reserve
                .filter(|_| mon.is_primary || multi_monitor_docks)
                .map(|(p, dip)| (p, (dip * scale).round() as i32));
            let target = target_area(mon.bounds, original, replace_taskbar, top, dock);
            if mon.work_area != target {
                // rcWork itself can cause a resize. A video or game on a
                // secondary screen must be left alone even with primary active.
                if fullscreen_on(mon.id) || !set_monitor_work_area(target) {
                    complete = false;
                    continue;
                }
                changed = true;
            }
            if !replace_taskbar && top == 0 && dock.is_none() {
                self.originals.remove(&mon.id.0);
                continue;
            }
            self.originals.insert(
                mon.id.0,
                Saved {
                    bounds: mon.bounds,
                    dpi: mon.dpi,
                    original,
                    applied: target,
                },
            );
            if contracted(mon.work_area, prev.map(|s| s.applied), target) {
                self.active.push((target, mon.bounds));
            }
        }
        (changed, complete)
    }

    #[must_use]
    pub fn active_regions(&self) -> &[(PhysicalRect, PhysicalRect)] {
        &self.active
    }
    pub fn disarm(&mut self) {
        self.active.clear();
        self.originals.clear();
    }
    pub fn restore(&mut self) {
        if crate::watchdog::revoked() {
            self.disarm();
            return;
        }
        if self.originals.is_empty() {
            return;
        }
        for mon in enumerate_monitors() {
            if let Some(saved) = self.originals.get(&mon.id.0)
                && saved.bounds == mon.bounds
                && saved.dpi == mon.dpi
                && saved.applied == mon.work_area
                && saved.original != mon.work_area
            {
                let _ = set_primary_work_area(saved.original);
            }
        }
        self.disarm();
    }
}
impl Drop for WorkAreaReservation {
    fn drop(&mut self) {
        self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MON: PhysicalRect = PhysicalRect {
        left: -1920,
        top: -400,
        right: 0,
        bottom: 680,
    };
    #[test]
    fn emergency_restore_rejects_recycled_monitor_handles_and_changed_dpi() {
        let saved = core_types::MonitorInfo {
            id: core_types::MonitorId(7),
            device_name: "DISPLAY2".into(),
            bounds: MON,
            work_area: PhysicalRect {
                bottom: MON.bottom - 44,
                ..MON
            },
            dpi: 144,
            refresh_hz: 60,
            is_primary: false,
            is_hdr: false,
            is_oled_hint: false,
        };
        let mut current = saved.clone();
        current.work_area = MON;
        assert!(matches_monitor(&saved, &current));
        current.dpi = 96;
        assert!(!matches_monitor(&saved, &current));
        current.dpi = saved.dpi;
        current.device_name = "DISPLAY3".into();
        assert!(!matches_monitor(&saved, &current));
        current.device_name = saved.device_name.clone();
        current.bounds.left += 1;
        assert!(!matches_monitor(&saved, &current));
    }
    #[test]
    fn only_a_new_contraction_can_reflow_maximized_windows() {
        let bar = PhysicalRect {
            top: MON.top + 26,
            ..MON
        };
        assert!(contracted(MON, None, bar));
        assert!(!contracted(bar, Some(bar), bar));
        assert!(!contracted(MON, Some(bar), bar));
        assert!(!contracted(bar, Some(bar), MON));
        let taller = PhysicalRect {
            top: MON.top + 39,
            ..MON
        };
        assert!(contracted(bar, Some(bar), taller));
    }
    #[test]
    fn dual_bar_respects_existing_work_area_and_never_stacks_its_own_inset() {
        let orig = PhysicalRect {
            left: -1860,
            bottom: 630,
            ..MON
        };
        let first = target_area(MON, orig, false, 39, None);
        assert_eq!(first, PhysicalRect { top: -361, ..orig });
        assert_eq!(target_area(MON, first, false, 39, None), first);
        assert_eq!(
            target_area(MON, orig, true, 39, Some((DockPosition::Top, 91))),
            PhysicalRect { top: -270, ..MON }
        );
    }
    #[test]
    fn releasing_one_edge_restores_its_space_without_hiding_the_bar() {
        let docked = target_area(MON, MON, true, 26, Some((DockPosition::Bottom, 90)));
        let hidden = target_area(MON, docked, true, 26, None);
        assert_eq!(docked.bottom, 590);
        assert_eq!(hidden.bottom, 680);
        assert_eq!(hidden.top, docked.top);
        assert_eq!(
            target_area(MON, hidden, true, 26, Some((DockPosition::Bottom, 90))),
            docked
        );
    }

    #[test]
    fn secondary_taskbar_can_be_vertical_or_absent() {
        let mut work = MON;
        subtract_taskbar_rect(
            &mut work,
            MON,
            RECT {
                left: 0,
                right: 70,
                top: 0,
                bottom: 1080,
            },
        );
        assert_eq!(work, MON);
        subtract_taskbar_rect(
            &mut work,
            MON,
            RECT {
                left: -55,
                right: 0,
                top: -400,
                bottom: 680,
            },
        );
        assert_eq!(work, PhysicalRect { right: -55, ..MON });
    }
}
