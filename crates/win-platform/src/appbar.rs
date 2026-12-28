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
    let mut rc = RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    };
    // SAFETY: Silent SPI_SETWORKAREA updates win32k rcWork without broadcasting WM_SETTINGCHANGE to Explorer.
    unsafe {
        SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some((&raw mut rc).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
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
    let cy = (tr.top + tr.bottom) / 2;
    let mid_y = (mon_bounds.top + mon_bounds.bottom) / 2;
    if cy >= mid_y {
        work.bottom = tr.top.min(mon_bounds.bottom);
    } else {
        work.top = tr.bottom.max(mon_bounds.top);
    }
}

pub fn restore_default_work_area() {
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
        let _ = set_primary_work_area(work);
    }
}

#[derive(Debug, Default)]
pub struct WorkAreaReservation {
    originals: HashMap<u64, PhysicalRect>,
    active: Vec<(PhysicalRect, PhysicalRect)>,
}

impl WorkAreaReservation {
    pub fn sync_monitors(
        &mut self,
        top_bar_enabled: bool,
        multi_monitor_bars: bool,
        replace_taskbar: bool,
        dock_reserve: Option<(DockPosition, f32)>,
    ) -> bool {
        let monitors = enumerate_monitors();
        if monitors.is_empty() {
            return false;
        }
        let mut changed = false;
        let mut next_active = Vec::with_capacity(monitors.len());

        for mon in monitors {
            let orig = *self.originals.entry(mon.id.0).or_insert(mon.work_area);
            let scale = mon.scale_factor().factor();
            let has_bar = top_bar_enabled && (mon.is_primary || multi_monitor_bars);
            let top_bar_px = if has_bar {
                (26.0 * scale).round() as i32
            } else {
                0
            };
            let dock_px = if mon.is_primary {
                dock_reserve.map(|(p, dip)| (p, (dip * scale).round() as i32))
            } else {
                None
            };
            if top_bar_px <= 0 && !replace_taskbar && dock_px.is_none() {
                if mon.work_area != orig && set_monitor_work_area(orig) {
                    changed = true;
                }
                continue;
            }
            let mut target = PhysicalRect {
                left: mon.bounds.left,
                top: mon.bounds.top + top_bar_px.max(0),
                right: mon.bounds.right,
                bottom: if replace_taskbar {
                    mon.bounds.bottom
                } else {
                    orig.bottom.min(mon.bounds.bottom)
                },
            };
            if let Some((pos, px)) = dock_px {
                match pos {
                    DockPosition::Bottom => {
                        target.bottom = (target.bottom - px).max(target.top + 120)
                    }
                    DockPosition::Top => target.top = (target.top + px).min(target.bottom - 120),
                    DockPosition::Left => target.left = (target.left + px).min(target.right - 200),
                    DockPosition::Right => {
                        target.right = (target.right - px).max(target.left + 200)
                    }
                }
            }
            if mon.work_area != target && set_monitor_work_area(target) {
                changed = true;
            }
            next_active.push((target, mon.bounds));
        }

        self.active = next_active;
        changed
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
        if self.active.is_empty() && self.originals.is_empty() {
            return;
        }
        self.active.clear();
        if !self.originals.is_empty() {
            for orig in self.originals.values().copied() {
                let _ = set_primary_work_area(orig);
            }
            self.originals.clear();
        } else {
            restore_default_work_area();
        }
    }
}

impl Drop for WorkAreaReservation {
    fn drop(&mut self) {
        self.restore();
    }
}
