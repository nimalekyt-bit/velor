use core_types::{DockPosition, PhysicalRect};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
    SHAppBarMessage,
};

pub struct AppBarRegistration {
    hwnd: HWND,
}

impl AppBarRegistration {
    pub fn register(hwnd: HWND, position: DockPosition, rect: PhysicalRect) -> Self {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uEdge: edge_for(position),
            rc: RECT {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            },
            ..Default::default()
        };
        // SAFETY: Standard SHAppBarMessage registration for owned HWND.
        unsafe {
            SHAppBarMessage(ABM_NEW, &mut abd);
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
