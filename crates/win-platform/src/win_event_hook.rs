use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_NAMECHANGE,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MOVESIZEEND, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

static FOREGROUND_REVISION: AtomicU64 = AtomicU64::new(0);
pub fn foreground_revision() -> u64 {
    FOREGROUND_REVISION.load(Ordering::Acquire)
}
static TASKBAR_SHOWN: AtomicBool = AtomicBool::new(false);
static WINDOW_EVENTS_DIRTY: AtomicBool = AtomicBool::new(false);

// Record every foreground transition, including several between two frames.
// No Win32 or COM calls while the history lock is held.
static HISTORY: Mutex<Vec<isize>> = Mutex::new(Vec::new());
thread_local! {static MOVE_LOCATION:Cell<Option<HWINEVENTHOOK>>=const {Cell::new(None)};}
fn stop_move_hook() {
    if let Some(hook) = MOVE_LOCATION.take() {
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
}
fn start_move_hook(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{
        EVENT_OBJECT_LOCATIONCHANGE, GetWindowThreadProcessId,
    };
    stop_move_hook();
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return;
    }
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            None,
            Some(win_event_proc),
            pid,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if !hook.is_invalid() {
        MOVE_LOCATION.set(Some(hook));
    }
}

pub(crate) fn foreground_order() -> Vec<isize> {
    HISTORY.lock().map(|v| v.clone()).unwrap_or_default()
}

fn record(history: &mut Vec<isize>, id: isize, foreground: bool) {
    history.retain(|&previous| previous != id);
    if foreground {
        history.truncate(255);
        history.insert(0, id);
    }
}

pub struct WinEventWatcher {
    hooks: Vec<HWINEVENTHOOK>,
}

impl WinEventWatcher {
    #[must_use]
    pub fn install() -> Self {
        let ranges = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (
                windows::Win32::UI::WindowsAndMessaging::EVENT_SYSTEM_MOVESIZESTART,
                EVENT_SYSTEM_MOVESIZEEND,
            ),
            (EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
        ];
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let mut hooks = Vec::with_capacity(ranges.len());
        for (min_ev, max_ev) in ranges {
            // SAFETY: Registering out-of-context WinEvent hook on the message loop thread.
            let hook =
                unsafe { SetWinEventHook(min_ev, max_ev, None, Some(win_event_proc), 0, 0, flags) };
            if !hook.is_invalid() {
                hooks.push(hook);
            }
        }
        Self { hooks }
    }

    pub fn take_taskbar_shown(&self) -> bool {
        TASKBAR_SHOWN.swap(false, Ordering::AcqRel)
    }
    pub fn take_dirty(&self) -> bool {
        WINDOW_EVENTS_DIRTY.swap(false, Ordering::AcqRel)
    }
}

impl Drop for WinEventWatcher {
    fn drop(&mut self) {
        stop_move_hook();
        for hook in self.hooks.drain(..) {
            // SAFETY: Unhooking handle previously returned by SetWinEventHook.
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if id_object != OBJID_WINDOW.0 || hwnd.is_invalid() {
        return;
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        FOREGROUND_REVISION.fetch_add(1, Ordering::Release);
    }
    if event == windows::Win32::UI::WindowsAndMessaging::EVENT_SYSTEM_MOVESIZESTART {
        start_move_hook(hwnd);
    }
    if event == EVENT_OBJECT_DESTROY && crate::snap::destroyed(hwnd) {
        stop_move_hook();
    }
    if event == EVENT_SYSTEM_MOVESIZEEND {
        stop_move_hook();
    }
    crate::snap::observe(event, hwnd);
    if event == windows::Win32::UI::WindowsAndMessaging::EVENT_OBJECT_LOCATIONCHANGE {
        return;
    }
    if id_object == OBJID_WINDOW.0 && !hwnd.is_invalid() {
        use windows::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_SHOW, GetClassNameW};
        if event == EVENT_OBJECT_SHOW {
            let mut buf = [0u16; 32];
            // SAFETY: use only the window class, re-enumerate Explorer on the main loop.
            let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
            if ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"]
                .iter()
                .any(|s| buf[..n].iter().copied().eq(s.encode_utf16()))
            {
                TASKBAR_SHOWN.store(true, Ordering::Release);
            }
        }
        if matches!(event, EVENT_SYSTEM_FOREGROUND | EVENT_OBJECT_DESTROY)
            && let Ok(mut history) = HISTORY.try_lock()
        {
            record(
                &mut history,
                hwnd.0 as isize,
                event == EVENT_SYSTEM_FOREGROUND,
            );
        }
        if !WINDOW_EVENTS_DIRTY.swap(true, Ordering::AcqRel) {
            crate::wake::signal();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::record;
    #[test]
    fn recent_windows_are_unique_and_destroy_removes_the_handle() {
        let mut order = vec![];
        for id in [1, 2, 3, 2] {
            record(&mut order, id, true);
        }
        assert_eq!(order, [2, 3, 1]);
        record(&mut order, 3, false);
        assert_eq!(order, [2, 1]);
    }
}
