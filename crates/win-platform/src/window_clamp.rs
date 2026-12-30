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
    EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, WS_CAPTION, WS_EX_APPWINDOW,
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
    if unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut ext).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    }
    .is_err()
    {
        // GetWindowRect alone includes invisible resize borders. Guessing
        // their thickness can visibly shift a correctly placed window.
        return;
    }
    let zoomed = unsafe { IsZoomed(hwnd).as_bool() };
    let frame = physical(ext);
    let outer = physical(wr);
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 };
    if !can_adjust_frame(style, frame, outer, ctx.mon) {
        return;
    }
    let target = placement(ctx, frame, outer, zoomed);
    if !on_monitor(frame, ctx.mon) {
        return;
    }
    let Some(rect) = target else {
        record(hwnd, pid, ctx.work, zoomed, false);
        return;
    };
    // A pending switch, restore or DPI transition can change the outer
    // bounds between the DWM sample and the asynchronous placement request.
    let mut latest = RECT::default();
    let mut latest_pid = 0;
    if unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut latest_pid));
        GetWindowRect(hwnd, &mut latest).is_err()
            || latest_pid != pid
            || physical(latest) != outer
            || !IsZoomed(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
            || GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 != style
    } || !record(hwnd, pid, ctx.work, zoomed, true)
    {
        return;
    }
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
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

fn can_adjust_frame(
    style: u32,
    frame: PhysicalRect,
    outer: PhysicalRect,
    mon: PhysicalRect,
) -> bool {
    // Borderless popups (games, splash screens, video fullscreen) are never moved.
    // Framed WS_POPUP | WS_CAPTION windows (AyuGram, Telegram, Discord, Qt6 custom
    // titlebars) are ordinary maximized app windows and MUST stay below the top bar.
    let has_caption = (style & WS_CAPTION.0) == WS_CAPTION.0;
    if !has_caption || outer == mon {
        return false;
    }
    // Ignore spanning windows and stale DWM frames sampled mid-animation.
    // Ordinary maximized windows have a small invisible border around them.
    let margins = [
        frame.left - outer.left,
        frame.top - outer.top,
        outer.right - frame.right,
        outer.bottom - frame.bottom,
    ];
    margins.into_iter().all(|px| (0..=48).contains(&px))
        && frame.left >= mon.left - 2
        && frame.top >= mon.top - 2
        && frame.right <= mon.right + 2
        && frame.bottom <= mon.bottom + 2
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
    // Restored, snapped, manually positioned and borderless windows belong to
    // the user. Newly maximized windows already use the current rcWork.
    if !zoomed {
        return None;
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
    use windows::Win32::UI::WindowsAndMessaging::WS_POPUP;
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
    fn zoomed_fullscreen_spanning_or_stale_dwm_samples_are_not_repositioned() {
        let mon = area().mon;
        let caption = WS_CAPTION.0;
        let outer = rect(-8, -8, 1928, 1088);
        assert!(can_adjust_frame(caption, mon, outer, mon));
        assert!(!can_adjust_frame(caption, mon, mon, mon));
        assert!(!can_adjust_frame(0, mon, mon, mon));
        assert!(!can_adjust_frame(caption | WS_POPUP.0, mon, mon, mon));
        // AyuGram / Telegram / Qt6 framed maximized window: WS_POPUP | WS_CAPTION with outer != mon.
        assert!(can_adjust_frame(0x97CF_0000, mon, outer, mon));
        let spanning = rect(-500, 0, 1850, 1080);
        assert!(!can_adjust_frame(caption, spanning, spanning, mon));
        assert!(!can_adjust_frame(caption, area().work, outer, mon));
    }
    #[test]
    fn restored_windows_keep_user_dimensions_even_at_the_bottom() {
        let frame = rect(10, 0, 1050, 985);
        let outer = rect(2, -8, 1058, 993);
        assert_eq!(placement(&area(), frame, outer, false), None);
        assert_eq!(placement(&area(), area().mon, outer, false), None);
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
