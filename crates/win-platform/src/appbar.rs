use core_types::{DockPosition, PhysicalRect};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsWindowVisible, SPI_GETWORKAREA, SPI_SETWORKAREA, SPIF_SENDCHANGE,
    SPIF_UPDATEINIFILE, SystemParametersInfoW,
};

use crate::display_topology::enumerate_monitors;
use crate::taskbar_hider::find_explorer_taskbar;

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

pub fn set_primary_work_area(rect: PhysicalRect) -> bool {
    let mut rc = RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    };
    // SAFETY: Standard SystemParametersInfoW(SPI_SETWORKAREA) broadcasting WM_SETTINGCHANGE.
    unsafe {
        SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some((&raw mut rc).cast()),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .is_ok()
    }
}

pub fn restore_default_work_area() {
    let monitors = enumerate_monitors();
    let Some(mon) = monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
    else {
        return;
    };
    let mut work = mon.bounds;
    if let Some(tray) = find_explorer_taskbar() {
        let mut tr = RECT::default();
        // SAFETY: Querying restored Explorer taskbar visibility and bounds.
        let visible =
            unsafe { IsWindowVisible(tray).as_bool() && GetWindowRect(tray, &mut tr).is_ok() };
        if visible {
            let cy = (tr.top + tr.bottom) / 2;
            let mid_y = (mon.bounds.top + mon.bounds.bottom) / 2;
            if cy >= mid_y {
                work.bottom = tr.top.min(mon.bounds.bottom);
            } else {
                work.top = tr.bottom.max(mon.bounds.top);
            }
        }
    }
    let _ = set_primary_work_area(work);
}

#[derive(Debug, Default)]
pub struct WorkAreaReservation {
    original: Option<PhysicalRect>,
    active: Option<PhysicalRect>,
}

impl WorkAreaReservation {
    pub fn sync(
        &mut self,
        mon_bounds: PhysicalRect,
        top_bar_px: i32,
        replace_taskbar: bool,
    ) -> bool {
        if self.original.is_none() {
            self.original = get_primary_work_area();
        }
        let orig = self.original.unwrap_or(mon_bounds);
        if top_bar_px <= 0 && !replace_taskbar {
            if self.active.is_some() {
                self.restore();
                return true;
            }
            return false;
        }
        let target = PhysicalRect {
            left: mon_bounds.left,
            top: mon_bounds.top + top_bar_px.max(0),
            right: mon_bounds.right,
            bottom: if replace_taskbar {
                mon_bounds.bottom
            } else {
                orig.bottom.min(mon_bounds.bottom)
            },
        };
        if self.active == Some(target) {
            return false;
        }
        if set_primary_work_area(target) {
            self.active = Some(target);
            return true;
        }
        false
    }

    #[must_use]
    pub fn active_rect(&self) -> Option<PhysicalRect> {
        self.active
    }

    pub fn restore(&mut self) {
        if self.active.take().is_some() {
            if let Some(orig) = self.original {
                let _ = set_primary_work_area(orig);
            } else {
                restore_default_work_area();
            }
        }
    }
}

impl Drop for WorkAreaReservation {
    fn drop(&mut self) {
        self.restore();
    }
}
