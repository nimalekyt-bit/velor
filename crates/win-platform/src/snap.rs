//! Observe explicit native move gestures. Never move or resize another window.
use core_types::PhysicalRect;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Left,
    Right,
    Maximize,
}
#[derive(Clone, Copy)]
pub enum Event {
    Move(isize),
    End,
    Key(isize, Zone),
}
static MOVING: AtomicIsize = AtomicIsize::new(0);
static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
fn push(event: Event) {
    if let Ok(mut queue) = EVENTS.try_lock() {
        if matches!((queue.last(),event),(Some(Event::Move(a)),Event::Move(b)) if *a==b) {
            queue.pop();
        }
        if queue.len() == 16 {
            queue.remove(0);
        }
        queue.push(event);
        crate::wake::signal();
    }
}
pub fn take() -> Vec<Event> {
    EVENTS
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}
pub(crate) fn destroyed(hwnd: HWND) -> bool {
    let moving = MOVING
        .compare_exchange(hwnd.0 as isize, 0, Ordering::AcqRel, Ordering::Acquire)
        .is_ok();
    if moving {
        push(Event::End);
    }
    moving
}
pub(crate) fn observe(event: u32, hwnd: HWND) {
    let id = hwnd.0 as isize;
    match event {
        EVENT_SYSTEM_MOVESIZESTART => {
            MOVING.store(id, Ordering::Release);
            push(Event::Move(id));
        }
        EVENT_OBJECT_LOCATIONCHANGE if MOVING.load(Ordering::Acquire) == id => {
            push(Event::Move(id))
        }
        EVENT_SYSTEM_MOVESIZEEND if MOVING.swap(0, Ordering::AcqRel) != 0 => push(Event::End),
        _ => {}
    }
}
pub(crate) fn key(vk: u16, down: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let zone = match vk {
        0x25 => Zone::Left,
        0x27 => Zone::Right,
        0x26 => Zone::Maximize,
        _ => return,
    };
    let pressed = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) < 0 };
    if down
        && (pressed(VK_LWIN) || pressed(VK_RWIN))
        && ![VK_CONTROL, VK_SHIFT, VK_MENU].into_iter().any(pressed)
    {
        push(Event::Key(
            unsafe { GetForegroundWindow() }.0 as isize,
            zone,
        ));
    }
}
pub fn eligible(id: isize) -> bool {
    let hwnd = HWND(id as *mut _);
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        pid != std::process::id()
            && IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
            && style & WS_THICKFRAME.0 != 0
            && (style & WS_CAPTION.0) == WS_CAPTION.0
            && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) == 0
            && GetForegroundWindow() == hwnd
    }
}
pub fn cursor() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some((p.x, p.y))
}
pub fn window_center(id: isize) -> Option<(i32, i32)> {
    let mut r = windows::Win32::Foundation::RECT::default();
    unsafe { GetWindowRect(HWND(id as *mut _), &mut r) }.ok()?;
    Some((
        r.left + (r.right - r.left) / 2,
        r.top + (r.bottom - r.top) / 2,
    ))
}
pub fn edge(work: PhysicalRect, point: (i32, i32), dpi: f32) -> Option<Zone> {
    let (x, y) = point;
    let edge = (12. * dpi).round() as i32;
    if y < work.top - edge || y >= work.bottom || x < work.left - edge || x > work.right + edge {
        return None;
    }
    if x <= work.left + edge {
        Some(Zone::Left)
    } else if x >= work.right - edge {
        Some(Zone::Right)
    } else if y <= work.top + edge {
        Some(Zone::Maximize)
    } else {
        None
    }
}
pub fn target(work: PhysicalRect, zone: Zone) -> PhysicalRect {
    let mid = work.left + work.width() / 2;
    match zone {
        Zone::Left => PhysicalRect { right: mid, ..work },
        Zone::Right => PhysicalRect { left: mid, ..work },
        Zone::Maximize => work,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snap_respects_negative_work_area_and_dpi() {
        let work = PhysicalRect {
            left: -1920,
            top: 32,
            right: 0,
            bottom: 1040,
        };
        for dpi in [1., 1.25, 1.5, 2.] {
            assert_eq!(edge(work, (-1918, 500), dpi), Some(Zone::Left));
            assert_eq!(edge(work, (-800, 35), dpi), Some(Zone::Maximize));
            assert_eq!(edge(work, (-800, 600), dpi), None);
            assert_eq!(edge(work, (100, 600), dpi), None);
            for zone in [Zone::Left, Zone::Right, Zone::Maximize] {
                let t = target(work, zone);
                assert!(
                    t.left >= work.left
                        && t.right <= work.right
                        && t.top == work.top
                        && t.bottom == work.bottom
                );
            }
        }
    }
}
