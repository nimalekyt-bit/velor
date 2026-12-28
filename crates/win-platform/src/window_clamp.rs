use core_types::PhysicalRect;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClassNameW, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

struct ClampCtx {
    work: PhysicalRect,
    mon: PhysicalRect,
    self_pid: u32,
}

// An asynchronous request can still be in the owner's queue on the next
// WinEvent. Remember its destination. If an app rejects the size, do not
// fight it again every few seconds.
#[derive(Clone, Copy)]
struct Attempt {
    pid: u32,
    work: PhysicalRect,
    zoomed: bool,
    requested: Instant,
    seen: Instant,
    settled: bool,
}
static CLAMP_HISTORY: OnceLock<Mutex<HashMap<isize, Attempt>>> = OnceLock::new();

fn should_send(previous: Option<Attempt>, current: Attempt) -> bool {
    let Some(old) = previous else {
        return true;
    };
    old.pid != current.pid
        || old.work != current.work
        || old.zoomed != current.zoomed
        || (old.settled && current.requested.duration_since(old.requested).as_millis() >= 450)
}

fn record(hwnd: HWND, pid: u32, work: PhysicalRect, zoomed: bool, needed: bool) -> bool {
    let map = CLAMP_HISTORY.get_or_init(|| Mutex::new(HashMap::new()));
    let Ok(mut guard) = map.lock() else {
        return false;
    };
    let now = Instant::now();
    let key = hwnd.0 as isize;
    if let Some(old) = guard.get_mut(&key) {
        old.seen = now;
        if !needed {
            old.settled = true;
            return false;
        }
    }
    if !needed {
        return false;
    }
    let attempt = Attempt {
        pid,
        work,
        zoomed,
        requested: now,
        seen: now,
        settled: false,
    };
    if !should_send(guard.get(&key).copied(), attempt) {
        return false;
    }
    guard.retain(|_, entry| now.duration_since(entry.seen).as_secs() < 120);
    guard.insert(key, attempt);
    true
}

pub fn clamp_windows_to_work_area(work: PhysicalRect, mon: PhysicalRect) {
    // SAFETY: Querying left mouse button async state so user window drags are never interrupted.
    if unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } < 0 {
        return;
    }
    let mut ctx = ClampCtx {
        work,
        mon,
        self_pid: std::process::id(),
    };
    let ptr = (&raw mut ctx).cast::<std::ffi::c_void>();
    // SAFETY: EnumWindows synchronously invokes clamp_enum_proc with valid pointer to ctx.
    unsafe {
        let _ = EnumWindows(Some(clamp_enum_proc), LPARAM(ptr as isize));
    }
}

unsafe extern "system" fn clamp_enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &*(lparam.0 as *const ClampCtx) };
    unsafe {
        if !IsWindowVisible(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
            || GetWindowTextLengthW(hwnd) <= 0
        {
            return BOOL(1);
        }
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_TOPMOST.0) != 0 {
            return BOOL(1);
        }
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0 && (ex_style & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut pid = 0_u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.self_pid {
            return BOOL(1);
        }
        let mut cloaked = 0_u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        let mut cls_buf = [0_u16; 64];
        let cls_len = GetClassNameW(hwnd, &mut cls_buf) as usize;
        let cls = String::from_utf16_lossy(&cls_buf[..cls_len]);
        if matches!(
            cls.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return BOOL(1);
        }
        clamp_single_window(hwnd, ctx, pid);
    }
    BOOL(1)
}

unsafe fn clamp_single_window(hwnd: HWND, ctx: &ClampCtx, pid: u32) {
    let mut wr = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut wr).is_err() } {
        return;
    }
    let mut ext = wr;
    let _ = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut ext).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    };
    let zoomed = unsafe { IsZoomed(hwnd).as_bool() };
    let frame = physical(ext);
    let outer = physical(wr);
    let target = placement(ctx, frame, outer, zoomed);
    if !on_monitor(frame, ctx.mon) || !record(hwnd, pid, ctx.work, zoomed, target.is_some()) {
        return;
    }
    let Some(rect) = target else {
        return;
    };
    let mut flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    if !zoomed {
        flags |= SWP_NOSIZE;
    }
    // SAFETY: enum_proc validated this visible, non-minimized top-level window.
    // Keep the existing maximization state, focus, z-order and restore bounds.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            flags,
        )
    };
}

fn physical(r: RECT) -> PhysicalRect {
    PhysicalRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

fn on_monitor(frame: PhysicalRect, mon: PhysicalRect) -> bool {
    let cx = frame.left + frame.width() / 2;
    let cy = frame.top + frame.height() / 2;
    cx >= mon.left && cx < mon.right && cy >= mon.top && cy < mon.bottom
}

fn placement(
    ctx: &ClampCtx,
    frame: PhysicalRect,
    outer: PhysicalRect,
    zoomed: bool,
) -> Option<PhysicalRect> {
    let mon = ctx.mon;
    let work = ctx.work;
    if !on_monitor(frame, mon)
        || work.width() < 200
        || work.height() < 120
        || frame.height() <= 0
        || frame.width() <= 0
    {
        return None;
    }
    if !zoomed {
        // Avoid games, borderless full-screen video and windows intentionally
        // spanning vertically stacked screens. Never resize a restored window.
        if work.top <= mon.top
            || frame.top >= work.top - 2
            || frame.top < mon.top - 12
            || (frame.left <= mon.left + 2
                && frame.right >= mon.right - 2
                && frame.bottom >= mon.bottom - 2
                && frame.top <= mon.top + 2)
        {
            return None;
        }
        let dy = work.top - frame.top;
        return Some(PhysicalRect {
            top: outer.top + dy,
            bottom: outer.bottom + dy,
            ..outer
        });
    }
    // Do not stretch a maximized app with a custom maximum size merely because
    // there is unoccupied space below it. Honour the invisible DWM frame.
    let overlaps = frame.top < work.top - 2
        || frame.left < work.left - 2
        || frame.right > work.right + 2
        || frame.bottom > work.bottom + 2;
    if !overlaps {
        return None;
    }
    let width = frame.width().min(work.width());
    let height = frame.height().min(work.height());
    let left = frame.left.clamp(work.left, work.right - width);
    let top = frame.top.clamp(work.top, work.bottom - height);
    Some(PhysicalRect {
        left: left - (frame.left - outer.left).max(0),
        top: top - (frame.top - outer.top).max(0),
        right: left + width + (outer.right - frame.right).max(0),
        bottom: top + height + (outer.bottom - frame.bottom).max(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PhysicalRect {
        PhysicalRect {
            left,
            top,
            right,
            bottom,
        }
    }
    fn area() -> ClampCtx {
        ClampCtx {
            mon: rect(0, 0, 1920, 1080),
            work: rect(0, 39, 1920, 991),
            self_pid: 0,
        }
    }
    #[test]
    fn restored_windows_keep_user_dimensions_even_at_the_bottom() {
        let frame = rect(10, 0, 1050, 985);
        let outer = rect(2, -8, 1058, 993);
        let result = placement(&area(), frame, outer, false).unwrap();
        assert_eq!(result, rect(2, 31, 1058, 1032));
        assert_eq!(result.height(), outer.height());
        assert_eq!(
            placement(&area(), rect(10, 39, 1050, 1024), result, false),
            None
        );
    }
    #[test]
    fn fullscreen_spanning_and_neighbouring_windows_remain_untouched() {
        for r in [
            area().mon,
            rect(20, -200, 1220, 800),
            rect(-1240, 0, -40, 860),
        ] {
            assert_eq!(placement(&area(), r, r, false), None);
        }
    }
    #[test]
    fn maximized_preserves_frame_and_does_not_grow_constrained_apps() {
        let source = rect(-8, -8, 1928, 1088);
        assert_eq!(
            placement(&area(), area().mon, source, true),
            Some(rect(-8, 31, 1928, 999))
        );
        let custom = rect(40, 39, 900, 702);
        assert_eq!(placement(&area(), custom, custom, true), None);
    }
    #[test]
    fn negative_coordinates_and_a_vertical_dock_are_respected() {
        let ctx = ClampCtx {
            mon: rect(-1920, -300, 0, 780),
            work: rect(-1820, -274, 0, 780),
            self_pid: 0,
        };
        assert_eq!(placement(&ctx, ctx.mon, ctx.mon, true), Some(ctx.work));
        let rounded = rect(-1822, -275, 0, 780);
        assert_eq!(placement(&ctx, rounded, rounded, true), None);
    }
    #[test]
    fn rejected_or_pending_requests_do_not_loop_and_pid_reuse_is_safe() {
        let t = Instant::now();
        let old = Attempt {
            pid: 1,
            work: area().work,
            zoomed: true,
            requested: t,
            seen: t,
            settled: false,
        };
        let later = Attempt {
            requested: t + std::time::Duration::from_secs(20),
            ..old
        };
        assert!(!should_send(Some(old), later));
        assert!(should_send(
            Some(Attempt {
                settled: true,
                ..old
            }),
            later
        ));
        assert!(should_send(Some(old), Attempt { pid: 4, ..later }));
        assert!(should_send(
            Some(old),
            Attempt {
                work: area().mon,
                ..later
            }
        ));
    }
}
