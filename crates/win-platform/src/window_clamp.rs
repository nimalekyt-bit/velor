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

static CLAMP_HISTORY: OnceLock<Mutex<HashMap<isize, (u8, Instant)>>> = OnceLock::new();

fn allow_clamp_attempt(hwnd: HWND) -> bool {
    let map = CLAMP_HISTORY.get_or_init(|| Mutex::new(HashMap::new()));
    let Ok(mut guard) = map.lock() else {
        return false;
    };
    let now = Instant::now();
    let key = hwnd.0 as isize;
    if let Some((count, last)) = guard.get_mut(&key) {
        let elapsed = now.duration_since(*last).as_secs_f32();
        if *count >= 2 {
            if elapsed < 15.0 {
                return false;
            }
            *count = 1;
            *last = now;
            return true;
        }
        if elapsed > 3.0 {
            *count = 1;
        } else {
            *count = count.saturating_add(1);
        }
        *last = now;
        true
    } else {
        guard.insert(key, (1, now));
        true
    }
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
        clamp_single_window(hwnd, ctx);
    }
    BOOL(1)
}

unsafe fn clamp_single_window(hwnd: HWND, ctx: &ClampCtx) {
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
    let cx = (ext.left + ext.right) / 2;
    let cy = (ext.top + ext.bottom) / 2;
    if cx < ctx.mon.left || cx >= ctx.mon.right || cy < ctx.mon.top || cy >= ctx.mon.bottom {
        return;
    }

    let zoomed = unsafe { IsZoomed(hwnd).as_bool() };
    let borderless_fullscreen = !zoomed
        && ext.left <= ctx.mon.left
        && ext.right >= ctx.mon.right
        && ext.top <= ctx.mon.top
        && ext.bottom >= ctx.mon.bottom;
    if borderless_fullscreen {
        return;
    }

    let pads = [
        (ext.left - wr.left).max(0),
        (ext.top - wr.top).max(0),
        (wr.right - ext.right).max(0),
        (wr.bottom - ext.bottom).max(0),
    ];

    if zoomed {
        clamp_zoomed_window(hwnd, &ext, ctx, pads);
    } else {
        clamp_normal_window(hwnd, &wr, &ext, ctx, pads);
    }
}

fn clamp_zoomed_window(hwnd: HWND, ext: &RECT, ctx: &ClampCtx, pads: [i32; 4]) {
    let needs_fix = ext.top < ctx.work.top - 2 || (ext.bottom - ctx.work.bottom).abs() > 8;
    if !needs_fix || !allow_clamp_attempt(hwnd) {
        return;
    }
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            ctx.work.left - pads[0],
            ctx.work.top - pads[1],
            ctx.work.width() + pads[0] + pads[2],
            ctx.work.height() + pads[1] + pads[3],
            flags,
        )
    };
}

fn clamp_normal_window(hwnd: HWND, wr: &RECT, ext: &RECT, ctx: &ClampCtx, pads: [i32; 4]) {
    if ext.top >= ctx.work.top - 2 || !allow_clamp_attempt(hwnd) {
        return;
    }
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    let new_top = ctx.work.top - pads[1];
    let cur_h = wr.bottom - wr.top;
    let max_h = (ctx.work.height() + pads[1] + pads[3]).max(160);
    if new_top + cur_h > ctx.work.bottom + pads[3] {
        let new_h = cur_h.min(max_h).max(160);
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                None,
                wr.left,
                new_top,
                wr.right - wr.left,
                new_h,
                flags,
            )
        };
    } else {
        let _ = unsafe { SetWindowPos(hwnd, None, wr.left, new_top, 0, 0, flags | SWP_NOSIZE) };
    }
}
