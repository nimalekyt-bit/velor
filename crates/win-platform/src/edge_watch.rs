//! Wake only when the pointer enters or leaves a configured monitor edge.
use core_types::PhysicalRect;
use std::sync::Mutex;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
struct State {
    rects: Vec<PhysicalRect>,
    inside: bool,
}
static STATE: Mutex<State> = Mutex::new(State {
    rects: Vec::new(),
    inside: false,
});
pub struct Watch {
    hook: HHOOK,
    rects: Vec<PhysicalRect>,
}
unsafe extern "system" fn callback(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0
        && w.0 as u32 == WM_MOUSEMOVE
        && let Ok(mut state) = STATE.try_lock()
    {
        let p = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) }.pt;
        let inside = state
            .rects
            .iter()
            .any(|r| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom);
        if inside != state.inside {
            state.inside = inside;
            crate::wake::signal();
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}
impl Watch {
    pub fn sync(slot: &mut Option<Self>, rects: Vec<PhysicalRect>) {
        if slot.as_ref().is_some_and(|s| s.rects == rects) {
            return;
        }
        *slot = None;
        if rects.is_empty() {
            return;
        }
        if let Ok(hook) = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(callback), None, 0) } {
            if let Ok(mut state) = STATE.lock() {
                state.rects = rects.clone();
                state.inside = false;
            }
            *slot = Some(Self { hook, rects });
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.hook);
        }
        if let Ok(mut state) = STATE.lock() {
            state.rects.clear();
            state.inside = false;
        }
    }
}
