use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE,
    EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS,
};

static WINDOW_EVENTS_DIRTY: AtomicBool = AtomicBool::new(false);
static LOCATION_EVENTS_DIRTY: AtomicBool = AtomicBool::new(false);

pub struct WinEventWatcher {
    hooks: Vec<HWINEVENTHOOK>,
}

impl WinEventWatcher {
    #[must_use]
    pub fn install() -> Self {
        let ranges = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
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

    pub fn take_dirty(&self) -> bool {
        WINDOW_EVENTS_DIRTY.swap(false, Ordering::AcqRel)
    }

    pub fn take_location_dirty(&self) -> bool {
        LOCATION_EVENTS_DIRTY.swap(false, Ordering::AcqRel)
    }
}

impl Drop for WinEventWatcher {
    fn drop(&mut self) {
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
    if id_object == OBJID_WINDOW.0 && !hwnd.is_invalid() {
        if event == EVENT_OBJECT_LOCATIONCHANGE {
            LOCATION_EVENTS_DIRTY.store(true, Ordering::Release);
        } else {
            WINDOW_EVENTS_DIRTY.store(true, Ordering::Release);
        }
    }
}
