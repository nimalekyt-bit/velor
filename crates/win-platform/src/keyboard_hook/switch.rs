//! Only consume a switch when the UI recently reported usable windows.
use super::{hook_state, pressed, pump_millis};
use std::sync::atomic::{AtomicU64, Ordering};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_CONTROL, VK_LMENU, VK_LWIN, VK_RMENU, VK_RWIN, VK_SHIFT,
};
pub const NEXT: u8 = 20;
pub const PREV: u8 = 21;
pub const ACCEPT: u8 = 22;
pub const CANCEL: u8 = 23;

// The asynchronous key state can trail a rapid modifier transition by one
// event. Remember the physical sequence on the hook thread only.
thread_local! {
    static MODS: std::cell::Cell<(u8,u64)> = const { std::cell::Cell::new((0,0)) };
}
fn modifiers(old: u8, vk: u16, down: bool) -> u8 {
    let bit = match vk {
        0xa4 | 0x12 => 1,
        0xa0 | 0x10 => 2,
        0xa1 => 4,
        0xa5 => 8,
        _ => 0,
    };
    if down { old | bit } else { old & !bit }
}
static HEART: AtomicU64 = AtomicU64::new(0);
static START: AtomicU64 = AtomicU64::new(0);
pub fn enable(on: bool) {
    let now = pump_millis() + 1;
    let old = HEART.swap(if on { now } else { 0 }, Ordering::AcqRel);
    if !on || now.saturating_sub(old) >= super::VALID_MS {
        START.store(0, Ordering::Release);
    }
}
#[must_use]
pub fn remote_session() -> bool {
    // SAFETY: querying a read-only system metric.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_REMOTESESSION,
        ) != 0
    }
}
pub fn held() -> bool {
    pressed(VK_LMENU)
}
pub fn cancel() {
    START.store(0, Ordering::Release);
}
fn decide(vk: u16, down: bool, active: bool, allowed: bool, reverse: bool) -> Option<u8> {
    match (vk, down) {
        (9, true) if allowed => Some(if reverse { PREV } else { NEXT }),
        (0xa4 | 0x12, false) if active => Some(ACCEPT),
        (27, true) if active => Some(CANCEL),
        (0x25 | 0x26, true) if active => Some(PREV),
        (0x27 | 0x28, true) if active => Some(NEXT),
        (13, true) if active => Some(ACCEPT),
        (0x10 | 0xa0 | 0xa1 | 0x12 | 0xa4, _) => None,
        (_, true) if active => Some(CANCEL),
        _ => None,
    }
}
pub(super) fn route(vk: u16, down: bool, alt_context: bool) -> bool {
    let now = pump_millis() + 1;
    let mods = MODS.with(|cell| {
        let (old, stamp) = cell.get();
        let held = if now.saturating_sub(stamp) < 180 {
            old
        } else {
            0
        };
        let next = modifiers(held, vk, down);
        cell.set((next, now));
        next
    });
    let ready = HEART.load(Ordering::Acquire);
    if ready == 0 || now.saturating_sub(ready) >= super::VALID_MS {
        cancel();
        return false;
    }
    let since = START.load(Ordering::Acquire);
    let active = since != 0 && now.saturating_sub(since) < 15000;
    if !active && vk != 9 {
        return false;
    }
    let allowed = vk == 9
        && (alt_context || pressed(VK_LMENU) || mods & 1 != 0)
        && mods & 8 == 0
        && !pressed(VK_RMENU)
        && !pressed(VK_CONTROL)
        && !pressed(VK_LWIN)
        && !pressed(VK_RWIN);
    let Some(code) = decide(
        vk,
        down,
        active,
        allowed,
        mods & 6 != 0 || pressed(VK_SHIFT),
    ) else {
        return false;
    };
    // Suppress menu activation for a consumed Alt+Tab, just as for Win+digit.
    if !active && matches!(code, NEXT | PREV) {
        let _ = super::mask_start(None);
    }
    let sent = hook_state()
        .sender
        .try_lock()
        .ok()
        .is_some_and(|slot| slot.as_ref().is_some_and(|s| s.send(code).is_ok()));
    if sent {
        crate::wake::signal();
    }
    if !sent || matches!(code, ACCEPT | CANCEL) {
        cancel();
    } else {
        START.store(now, Ordering::Release);
    }
    sent && (matches!(code, NEXT | PREV) || matches!(vk, 13 | 27))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shift_tab_requires_alt_and_no_selection_leaks_after_release() {
        assert_eq!(decide(9, true, false, false, true), None);
        assert_eq!(decide(9, true, false, true, true), Some(PREV));
        assert_eq!(decide(0xa0, false, true, false, false), None);
        assert_eq!(decide(0xa4, false, true, false, false), Some(ACCEPT));
        assert_eq!(decide(9, true, false, false, false), None);
    }
    #[test]
    fn rapid_reverse_then_forward_preserves_left_alt() {
        let mut m = 0;
        for (vk, down, expected) in [
            (0xa4, true, 1),
            (0xa1, true, 5),
            (9, true, 5),
            (0xa1, false, 1),
            (9, true, 1),
            (0xa4, false, 0),
        ] {
            m = modifiers(m, vk, down);
            assert_eq!(m, expected);
        }
    }
    #[test]
    fn native_and_altgr_pass_through() {
        assert_eq!(decide(9, true, false, false, false), None);
        assert_eq!(decide(0xa4, false, false, true, false), None);
        assert_eq!(decide(27, true, false, false, false), None);
    }
    #[test]
    fn held_reverse_release_cancel() {
        assert_eq!(decide(9, true, false, true, false), Some(NEXT));
        assert_eq!(decide(9, true, true, true, true), Some(PREV));
        assert_eq!(decide(0xa4, false, true, false, false), Some(ACCEPT));
        assert_eq!(decide(27, true, true, false, false), Some(CANCEL));
        assert_eq!(decide(0x73, true, true, false, false), Some(CANCEL));
    }
}
