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

#[must_use]
pub fn decode_nav_keydown(vk: u16) -> Option<u16> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_NEXT,
        VK_PRIOR, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
    };
    // SAFETY: Reading synchronous modifier key state during WM_KEYDOWN handling.
    let ctrl = unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0;
    if ctrl && (vk == 0x56 || vk == 0x41) {
        return Some(vk | 0x8000);
    }
    matches!(
        vk,
        x if x == VK_BACK.0
            || x == VK_DELETE.0
            || x == VK_RETURN.0
            || x == VK_UP.0
            || x == VK_DOWN.0
            || x == VK_LEFT.0
            || x == VK_RIGHT.0
            || x == VK_HOME.0
            || x == VK_END.0
            || x == VK_PRIOR.0
            || x == VK_NEXT.0
            || x == VK_TAB.0
    )
    .then_some(vk)
}
