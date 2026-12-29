//! Scoped dismissal subscriptions. No mouse or foreground polling while a popup is open.
use core_types::PhysicalRect;
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::{Accessibility::*, WindowsAndMessaging::*};
pub const DISMISS: u32 = WM_APP + 0x315;
struct Slot {
    hwnd: isize,
    body: PhysicalRect,
    anchor: PhysicalRect,
}
#[derive(Default)]
struct State {
    slots: Vec<Slot>,
    mouse: isize,
    keyboard: isize,
    foreground: isize,
}
static STATE: Mutex<State> = Mutex::new(State {
    slots: Vec::new(),
    mouse: 0,
    keyboard: 0,
    foreground: 0,
});
pub struct Watch(isize);
fn contains(r: PhysicalRect, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}
fn post(slot: &Slot) {
    unsafe {
        let _ = PostMessageW(HWND(slot.hwnd as *mut _), DISMISS, WPARAM(0), LPARAM(0));
    }
}
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0
        && matches!(w.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN)
        && let Ok(state) = STATE.try_lock()
    {
        let point = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) }.pt;
        for slot in &state.slots {
            if !contains(slot.body, point.x, point.y) && !contains(slot.anchor, point.x, point.y) {
                post(slot);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}
unsafe extern "system" fn foreground(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid != std::process::id()
        && let Ok(state) = STATE.try_lock()
    {
        for slot in &state.slots {
            post(slot);
        }
    }
}
unsafe extern "system" fn keyboard(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0
        && w.0 as u32 == WM_KEYDOWN
        && unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) }.vkCode == 27
        && let Ok(state) = STATE.try_lock()
        && !state.slots.is_empty()
    {
        for slot in &state.slots {
            post(slot);
        }
        return LRESULT(1);
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}
impl Watch {
    pub fn subscribe(hwnd: HWND, body: PhysicalRect, anchor: PhysicalRect) -> Option<Self> {
        let mut state = STATE.lock().ok()?;
        if state.slots.is_empty() {
            // SAFETY: callbacks only post messages and are removed when the last owned slot closes.
            unsafe {
                state.mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0).ok()?.0 as isize;
                state.keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), None, 0)
                    .ok()
                    .map_or(0, |h| h.0 as isize);
                state.foreground = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(foreground),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
                .0 as isize;
            }
        }
        let id = hwnd.0 as isize;
        state.slots.push(Slot {
            hwnd: id,
            body,
            anchor,
        });
        Some(Self(id))
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        if let Ok(mut state) = STATE.lock() {
            state.slots.retain(|s| s.hwnd != self.0);
            if state.slots.is_empty() {
                unsafe {
                    let _ = UnhookWindowsHookEx(HHOOK(state.mouse as *mut _));
                    if state.keyboard != 0 {
                        let _ = UnhookWindowsHookEx(HHOOK(state.keyboard as *mut _));
                    }
                    let _ = UnhookWinEvent(HWINEVENTHOOK(state.foreground as *mut _));
                }
                state.mouse = 0;
                state.keyboard = 0;
                state.foreground = 0;
            }
        }
    }
}
