//! The registering thread must release its own hotkeys. Give it a message
//! queue independent of the render thread and wait for revocation directly.
use super::HostWindow;
use crate::watchdog::{Owned, revocation_event, revoked};
use core_types::SpotlightShortcut;
use std::sync::{Arc, Mutex, atomic::Ordering, mpsc};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, INFINITE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_F11,
    VK_F12, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, PostMessageW,
    QS_HOTKEY, WM_HOTKEY,
};

enum Request {
    Spotlight(SpotlightShortcut, mpsc::Sender<bool>),
    Refresh,
    Stop,
}

struct Worker {
    tx: mpsc::Sender<Request>,
    wake: Arc<Owned>,
    thread: std::thread::JoinHandle<()>,
}

static WORKER: Mutex<Option<Worker>> = Mutex::new(None);

fn notify(request: Request) -> bool {
    WORKER.lock().is_ok_and(|worker| {
        worker
            .as_ref()
            .is_some_and(|worker| worker.tx.send(request).is_ok() && worker.wake.signal().is_ok())
    })
}

pub(crate) fn refresh_shortcuts() {
    notify(Request::Refresh);
}

pub(super) fn stop() {
    let worker = WORKER.lock().ok().and_then(|mut worker| worker.take());
    if let Some(worker) = worker {
        let _ = worker.tx.send(Request::Stop);
        let _ = worker.wake.signal();
        let _ = worker.thread.join();
    }
}

impl HostWindow {
    pub fn register_global_hotkeys(&self) {
        let _ = crate::session_watcher::register_session_notifications(self.hwnd);
        self.has_hotkeys.store(true, Ordering::Relaxed);
        let Ok(mut worker) = WORKER.lock() else {
            return;
        };
        if worker.is_some() {
            return;
        }
        // SAFETY: unnamed auto-reset event owned by this worker and its sender.
        let Ok(handle) = (unsafe { CreateEventW(None, false, false, None) }) else {
            return;
        };
        let wake = Arc::new(Owned(handle));
        let event = Arc::clone(&wake);
        let (tx, rx) = mpsc::channel();
        let hwnd = self.hwnd.0 as usize;
        if let Ok(thread) = std::thread::Builder::new()
            .name("velor-shortcuts".into())
            .spawn(move || serve(HWND(hwnd as *mut _), event, rx))
        {
            *worker = Some(Worker { tx, wake, thread });
        }
    }

    pub fn set_spotlight_shortcut(&self, shortcut: SpotlightShortcut, _registered: bool) -> bool {
        let (tx, rx) = mpsc::channel();
        notify(Request::Spotlight(shortcut, tx))
            && rx
                .recv_timeout(Duration::from_millis(200))
                .unwrap_or_default()
    }
}

fn serve(hwnd: HWND, wake: Arc<Owned>, rx: mpsc::Receiver<Request>) {
    let mut shortcut = SpotlightShortcut::Disabled;
    let mut revocation = revocation_event();
    let mut enabled = !revoked();
    if enabled {
        diagnostics();
    }
    loop {
        let mut handles = [wake.0, wake.0];
        let len = if enabled && let Some(event) = &revocation {
            handles[1] = event.0;
            2
        } else {
            1
        };
        // SAFETY: both events are held by Arc during the wait. No window is owned
        // by this thread, only thread-level WM_HOTKEY notifications.
        let result = unsafe {
            MsgWaitForMultipleObjectsEx(
                Some(&handles[..len]),
                INFINITE,
                QS_HOTKEY,
                MWMO_INPUTAVAILABLE,
            )
        };
        if result == WAIT_FAILED {
            break;
        }
        if enabled && revocation.as_ref().is_some_and(|event| event.signaled()) {
            release();
            enabled = false;
            crate::wake::signal();
        }
        if result == WAIT_OBJECT_0 {
            while let Ok(request) = rx.try_recv() {
                match request {
                    Request::Stop => {
                        release();
                        return;
                    }
                    Request::Refresh => {
                        revocation = revocation_event();
                        if !enabled && !revoked() {
                            diagnostics();
                            spotlight(shortcut);
                            enabled = true;
                        }
                    }
                    Request::Spotlight(next, ack) => {
                        shortcut = next;
                        let _ = ack.send(enabled && spotlight(next));
                    }
                }
            }
        }
        let mut msg = MSG::default();
        // SAFETY: post asynchronously to the owning host, which joins this thread before destruction.
        unsafe {
            while PeekMessageW(&mut msg, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool() {
                if msg.message == WM_HOTKEY && enabled && !revoked() {
                    let _ = PostMessageW(hwnd, WM_HOTKEY, msg.wParam, msg.lParam);
                }
            }
        }
    }
    release();
}

fn diagnostics() {
    for (id, key) in [(2, VK_F12), (3, VK_F11)] {
        // SAFETY: owned by this thread until release().
        let _ = unsafe {
            RegisterHotKey(
                None,
                id,
                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                u32::from(key.0),
            )
        };
    }
}

fn spotlight(shortcut: SpotlightShortcut) -> bool {
    // SAFETY: id 1 is reserved by this thread for Spotlight.
    unsafe {
        let _ = UnregisterHotKey(None, 1);
        let modifiers = match shortcut {
            SpotlightShortcut::Disabled => return false,
            SpotlightShortcut::AltSpace => MOD_ALT,
            SpotlightShortcut::CtrlAltSpace => MOD_CONTROL | MOD_ALT,
        };
        RegisterHotKey(None, 1, modifiers | MOD_NOREPEAT, u32::from(VK_SPACE.0)).is_ok()
    }
}

fn release() {
    for id in 1..=3 {
        // SAFETY: only registrations owned by this thread are affected.
        let _ = unsafe { UnregisterHotKey(None, id) };
    }
}
