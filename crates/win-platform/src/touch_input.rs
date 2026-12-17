use windows::Win32::Foundation::WPARAM;
use windows::Win32::UI::Input::Pointer::{GetPointerInfo, POINTER_INFO};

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
