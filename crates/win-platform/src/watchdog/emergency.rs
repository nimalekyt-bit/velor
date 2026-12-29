use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTSDisconnected, WTSFreeMemory, WTSINFOEXW,
    WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_BACK,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, PM_NOREMOVE, PM_REMOVE, PeekMessageW, WM_HOTKEY,
};
use windows::core::{PWSTR, Result};

pub(super) const ID: i32 = 0x564c;
pub(super) struct Hotkey;

impl Hotkey {
    pub(super) fn register() -> Result<Self> {
        // A preceding lease may be leaving its wait after an orderly disarm.
        // Retry briefly before refusing replacement if another program owns the key.
        for attempt in 0..=5 {
            // SAFETY: dedicated watchdog thread owns this registration and its message queue.
            let result = unsafe {
                RegisterHotKey(
                    None,
                    ID,
                    MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                    u32::from(VK_BACK.0),
                )
            };
            match result {
                Ok(()) => return Ok(Self),
                Err(err) if attempt == 5 => return Err(err),
                _ => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        unreachable!()
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: called on the registering watchdog thread.
        let _ = unsafe { UnregisterHotKey(None, ID) };
    }
}

pub(super) fn init_queue() {
    let mut msg = MSG::default();
    // SAFETY: create this thread's queue without consuming early requests.
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
}

pub(super) fn requested() -> bool {
    let mut msg = MSG::default();
    // SAFETY: locally owned MSG, the watchdog thread owns no windows.
    while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() } {
        if msg.message == WM_HOTKEY && msg.wParam.0 == ID as usize {
            return true;
        }
    }
    false
}

/// A heartbeat timeout during a lock or disconnect is not a hung UI.
/// A dead parent or the emergency key always restores immediately.
pub(super) fn session_inactive() -> bool {
    let mut buf = PWSTR::null();
    let mut len = 0;
    // SAFETY: WTS allocates the buffer. Check both length and union tag,
    // and release it exactly once on the successful query.
    unsafe {
        if WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buf,
            &mut len,
        )
        .is_err()
            || buf.is_null()
        {
            return false;
        }
        let inactive = if len as usize >= std::mem::size_of::<WTSINFOEXW>() {
            let info = buf.0.cast::<WTSINFOEXW>().read_unaligned();
            info.Level == 1 && {
                let session = info.Data.WTSInfoExLevel1;
                session.SessionFlags == WTS_SESSIONSTATE_LOCK as i32
                    || session.SessionState == WTSDisconnected
            }
        } else {
            false
        };
        WTSFreeMemory(buf.0.cast());
        inactive
    }
}

/// The parent's GUI queue may never dispatch another message. Remove only
/// that launch's Velor hosts from the topmost band, without taking focus.
pub(super) fn lower_dock_hosts(pid: u32) {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowThreadProcessId, HWND_NOTOPMOST, SWP_ASYNCWINDOWPOS,
        SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        let mut owner = 0;
        let mut buf = [0u16; 64];
        // SAFETY: pid refers to the live parent. Never target another program's windows.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut owner));
            if owner == param.0 as u32 {
                let n = GetClassNameW(hwnd, &mut buf) as usize;
                if buf[..n]
                    .iter()
                    .copied()
                    .eq("VelorDockHostWindow".encode_utf16())
                {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_ASYNCWINDOWPOS
                            | SWP_HIDEWINDOW
                            | SWP_NOACTIVATE
                            | SWP_NOMOVE
                            | SWP_NOSIZE,
                    );
                }
            }
        }
        BOOL(1)
    }
    // SAFETY: synchronous enumeration passes only a numeric process id.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(pid as isize)) };
}
