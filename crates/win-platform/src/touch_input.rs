use windows::Win32::Foundation::{HWND, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::Pointer::{GetPointerInfo, POINTER_INFO};
use windows::Win32::UI::WindowsAndMessaging::{
    PT_PEN, PT_TOUCH, WM_POINTERDOWN, WM_POINTERUP, WM_POINTERUPDATE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerAction {
    Down(i32, i32),
    Move(i32, i32),
    Up(i32, i32),
}

#[must_use]
pub fn pointer_screen_pos(wparam: WPARAM) -> Option<(i32, i32)> {
    let pointer_id = (wparam.0 & 0xFFFF) as u32;
    let mut info = POINTER_INFO::default();
    // SAFETY: Reading pointer info for a valid pointer ID from WM_POINTER*.
    let ok = unsafe { GetPointerInfo(pointer_id, &mut info).is_ok() };
    if ok {
        Some((info.ptPixelLocation.x, info.ptPixelLocation.y))
    } else {
        None
    }
}

#[must_use]
pub fn decode_pointer_msg(hwnd: HWND, msg: u32, wparam: WPARAM) -> Option<PointerAction> {
    if !matches!(msg, WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP) {
        return None;
    }
    let pointer_id = (wparam.0 & 0xFFFF) as u32;
    let mut info = POINTER_INFO::default();
    // SAFETY: Querying pointer info and converting screen coordinates to client coordinates for owned HWND.
    let ok = unsafe { GetPointerInfo(pointer_id, &mut info).is_ok() };
    if !ok || (info.pointerType != PT_TOUCH && info.pointerType != PT_PEN) {
        return None;
    }
    let mut pt = POINT {
        x: info.ptPixelLocation.x,
        y: info.ptPixelLocation.y,
    };
    unsafe {
        let _ = ScreenToClient(hwnd, &mut pt);
    }
    match msg {
        WM_POINTERDOWN => Some(PointerAction::Down(pt.x, pt.y)),
        WM_POINTERUPDATE => Some(PointerAction::Move(pt.x, pt.y)),
        WM_POINTERUP => Some(PointerAction::Up(pt.x, pt.y)),
        _ => None,
    }
}
