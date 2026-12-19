use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, MSG,
    PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardHookConfig {
    pub intercept_win_key: bool,
}

struct HookSharedState {
    enabled: AtomicBool,
    sender: Mutex<Option<Sender<u8>>>,
}

static HOOK_STATE: OnceLock<HookSharedState> = OnceLock::new();

fn hook_state() -> &'static HookSharedState {
    HOOK_STATE.get_or_init(|| HookSharedState {
        enabled: AtomicBool::new(false),
        sender: Mutex::new(None),
    })
}

pub struct DockHotkeyHook {
    enabled: Arc<AtomicBool>,
    thread_id: Arc<AtomicU32>,
    exited: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl DockHotkeyHook {
    #[must_use]
    pub fn start(enabled: bool) -> (Self, Receiver<u8>) {
        let (tx, rx) = mpsc::channel();
        let enabled_flag = Arc::new(AtomicBool::new(enabled));
        let thread_id = Arc::new(AtomicU32::new(0));
        let exited = Arc::new(AtomicBool::new(false));
        let state = hook_state();
        state.enabled.store(enabled, Ordering::Relaxed);
        if let Ok(mut guard) = state.sender.lock() {
            *guard = Some(tx);
        }

        let tid_clone = Arc::clone(&thread_id);
        let exited_clone = Arc::clone(&exited);
        let handle = std::thread::Builder::new()
            .name("velor-kbd-hook".to_owned())
            .spawn(move || {
                // SAFETY: Installing a thread-local low-level keyboard hook and running its message loop.
                unsafe {
                    let tid = GetCurrentThreadId();
                    tid_clone.store(tid, Ordering::Release);
                    let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), None, 0);
                    if let Ok(hhook) = hook {
                        let mut msg = MSG::default();
                        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                            let _ = TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        let _ = UnhookWindowsHookEx(hhook);
                    }
                }
                exited_clone.store(true, Ordering::Release);
            })
            .ok();

        (
            Self {
                enabled: enabled_flag,
                thread_id,
                exited,
                handle,
            },
            rx,
        )
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
        hook_state().enabled.store(enabled, Ordering::Relaxed);
    }
}

impl Drop for DockHotkeyHook {
    fn drop(&mut self) {
        let state = hook_state();
        state.enabled.store(false, Ordering::Relaxed);
        if let Ok(mut guard) = state.sender.lock() {
            *guard = None;
        }
        let tid = self.thread_id.load(Ordering::Acquire);
        if tid != 0 {
            // SAFETY: Posting WM_QUIT to the dedicated hook message thread so it unhooks cleanly.
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = self.handle.take() {
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(250);
            while !self.exited.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            if self.exited.load(Ordering::Acquire) {
                let _ = handle.join();
            }
        }
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32
        && (wparam.0 == WM_KEYDOWN as usize || wparam.0 == WM_SYSKEYDOWN as usize)
        && hook_state().enabled.load(Ordering::Relaxed)
    {
        // SAFETY: lparam points to a valid KBDLLHOOKSTRUCT when code == HC_ACTION.
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let vk = kb.vkCode;
        if (0x31..=0x39).contains(&vk) {
            let win_down = unsafe {
                GetAsyncKeyState(i32::from(VK_LWIN.0)) < 0
                    || GetAsyncKeyState(i32::from(VK_RWIN.0)) < 0
            };
            let ctrl_down = unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) < 0 };
            let alt_down = unsafe { GetAsyncKeyState(i32::from(VK_MENU.0)) < 0 };
            if win_down
                && !ctrl_down
                && !alt_down
                && let Ok(guard) = hook_state().sender.try_lock()
                && let Some(ref tx) = *guard
                && tx.send((vk - 0x30) as u8).is_ok()
            {
                return LRESULT(1);
            }
        }
    }
    // SAFETY: Forwarding unhandled key event down the hook chain.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
