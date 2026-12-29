mod gesture;
pub mod history;
pub mod switch;

use gesture::{Action, Gesture, Policy};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MBUTTON, VK_MENU,
    VK_RBUTTON, VK_RWIN, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
    WM_XBUTTONDOWN,
};

/// Dock slots use 1..=9. Zero toggles the launcher.
pub const LAUNCHER: u8 = 0;
const VALID_MS: u64 = 3000;

struct HookSharedState {
    policy: AtomicU32,
    last_pump: AtomicU64,
    sender: Mutex<Option<Sender<u8>>>,
}

static HOOK_STATE: OnceLock<HookSharedState> = OnceLock::new();

fn hook_state() -> &'static HookSharedState {
    HOOK_STATE.get_or_init(|| HookSharedState {
        policy: AtomicU32::new(0),
        last_pump: AtomicU64::new(0),
        sender: Mutex::new(None),
    })
}

pub struct DockHotkeyHook {
    thread_id: Arc<AtomicU32>,
    stopping: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl DockHotkeyHook {
    #[must_use]
    pub fn start(enabled: bool) -> (Self, Receiver<u8>) {
        let (tx, rx) = mpsc::channel();
        let thread_id = Arc::new(AtomicU32::new(0));
        let exited = Arc::new(AtomicBool::new(false));
        let state = hook_state();
        update_policy(Policy {
            launcher: false,
            slots: if enabled { 9 } else { 0 },
        });
        if let Ok(mut guard) = state.sender.lock() {
            *guard = Some(tx);
        }

        let stopping = Arc::new(AtomicBool::new(false));
        let stopping_clone = Arc::clone(&stopping);
        let tid_clone = Arc::clone(&thread_id);
        let exited_clone = Arc::clone(&exited);
        let handle = std::thread::Builder::new()
            .name("velor-kbd-hook".to_owned())
            .spawn(move || {
                // SAFETY: Installing a thread-local low-level keyboard hook and running its message loop.
                unsafe {
                    // Ensure PostThreadMessage can find this queue before publishing the id.
                    let mut msg = MSG::default();
                    let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                    let tid = GetCurrentThreadId();
                    tid_clone.store(tid, Ordering::SeqCst);
                    if stopping_clone.load(Ordering::SeqCst) {
                        exited_clone.store(true, Ordering::Release);
                        return;
                    }
                    let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), None, 0);
                    if let Ok(hhook) = hook {
                        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                            let _ = TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        stop_mouse_watch();
                        let _ = UnhookWindowsHookEx(hhook);
                    }
                }
                exited_clone.store(true, Ordering::Release);
            })
            .ok();

        (
            Self {
                thread_id,
                stopping,
                exited,
                handle,
            },
            rx,
        )
    }

    /// Returns false after a UI stall. Discard old actions instead of replaying
    /// them against a different foreground window when the UI recovers.
    pub fn configure(&self, slots: u8, launcher: bool) -> bool {
        update_policy(Policy { slots, launcher })
    }
}

fn update_policy(policy: Policy) -> bool {
    let state = hook_state();
    let now = pump_millis();
    let old = state.policy.load(Ordering::Relaxed);
    let fresh = now.saturating_sub(state.last_pump.load(Ordering::Relaxed)) < VALID_MS;
    let bits = policy.bits();
    if !fresh || (old & 31) != bits {
        // An off/on cycle while Win is held must also invalidate the gesture.
        state
            .policy
            .store((old & !31).wrapping_add(32) | bits, Ordering::Release);
    }
    state.last_pump.store(now, Ordering::Release);
    fresh
}

impl Drop for DockHotkeyHook {
    fn drop(&mut self) {
        let state = hook_state();
        history::enable(false);
        switch::enable(false);
        update_policy(Policy::default());
        if let Ok(mut guard) = state.sender.lock() {
            *guard = None;
        }
        self.stopping.store(true, Ordering::SeqCst);
        let tid = self.thread_id.load(Ordering::SeqCst);
        if tid != 0 && !self.exited.load(Ordering::Acquire) {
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

fn pump_millis() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

thread_local! {
    static GESTURE: Cell<Gesture> = Cell::new(Gesture::default());
    static MOUSE: Cell<Option<HHOOK>> = const { Cell::new(None) };
}

fn stop_mouse_watch() {
    if let Some(hook) = MOUSE.take() {
        // SAFETY: owned by this hook thread, never shared.
        unsafe {
            let _ = UnhookWindowsHookEx(hook);
        }
    }
}

fn cancel_tap() {
    let mut g = GESTURE.get();
    g.cancel();
    GESTURE.set(g);
    stop_mouse_watch();
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Observe clicks and wheel only during a possible tap. Never consume pointer input.
    if code == HC_ACTION as i32
        && matches!(
            wparam.0 as u32,
            WM_LBUTTONDOWN
                | WM_RBUTTONDOWN
                | WM_MBUTTONDOWN
                | WM_XBUTTONDOWN
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
        )
    {
        cancel_tap();
    }
    // SAFETY: the event is always forwarded unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn pressed(key: VIRTUAL_KEY) -> bool {
    // SAFETY: in a low-level hook this returns state immediately before this event.
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

fn key(vk: u16, flags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

/// A Win down must go straight through for shell shortcuts. On a confirmed
/// tap send a nonprinting, unassigned virtual key (VK_E8) before Win up in
/// the same batch. Only replace the physical up when the whole batch succeeds.
fn mask_start(release: Option<u16>) -> bool {
    let batch = [
        key(0xe8, Default::default()),
        key(0xe8, KEYEVENTF_KEYUP),
        key(
            release.unwrap_or(VK_LWIN.0),
            KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY,
        ),
    ];
    let count = if release.is_some() { 3 } else { 2 };
    // SAFETY: valid INPUT array with no text, pointers or private key state.
    // UIPI can reject the batch; the original key event then passes through.
    let sent = unsafe { SendInput(&batch[..count], std::mem::size_of::<INPUT>() as i32) };
    if sent == 1 {
        // SAFETY: release the mask key if just its down event was accepted.
        unsafe {
            let _ = SendInput(&batch[1..2], std::mem::size_of::<INPUT>() as i32);
        }
    }
    sent as usize == count
}

fn modifier_is_down() -> bool {
    [
        VK_CONTROL,
        VK_MENU,
        VK_SHIFT,
        VK_LBUTTON,
        VK_RBUTTON,
        VK_MBUTTON,
        VK_XBUTTON1,
        VK_XBUTTON2,
    ]
    .into_iter()
    .any(pressed)
}

fn start_mouse_watch() {
    stop_mouse_watch();
    // SAFETY: low-level hook callbacks execute on the installing thread.
    let watch = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) };
    if let Ok(hook) = watch {
        MOUSE.set(Some(hook));
    } else {
        cancel_tap();
    }
}

/// The hook already runs on this desktop. Only releasing Caps Lock needs an
/// immediate UI sample. Other keys do not add wakeups or enter an input log.
pub fn caps_lock() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
    // SAFETY: the UI thread has drained its message queue.
    unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0 }
}

fn route_chord(kb: &KBDLLHOOKSTRUCT, vk: u16, down: bool) -> bool {
    (vk == 0x56 && history::route(down))
        || switch::route(
            vk,
            down,
            kb.flags
                .contains(windows::Win32::UI::WindowsAndMessaging::LLKHF_ALTDOWN),
        )
}

fn dispatch(kb: &KBDLLHOOKSTRUCT, down: bool) -> bool {
    let shared = hook_state();
    let vk = kb.vkCode as u16;
    if !kb.flags.contains(LLKHF_INJECTED) {
        crate::snap::key(vk, down);
    }
    if !down && vk == windows::Win32::UI::Input::KeyboardAndMouse::VK_CAPITAL.0 {
        crate::wake::signal();
    }
    let mut g = GESTURE.get();
    if crate::watchdog::revoked()
        || pump_millis().saturating_sub(shared.last_pump.load(Ordering::Acquire)) >= VALID_MS
    {
        history::reset();
        switch::cancel();
        // A key may have been released while we were passing input through.
        // Never let a stale consumed digit swallow the user's next keystroke.
        g.reset();
        GESTURE.set(g);
        stop_mouse_watch();
        return false;
    }
    if kb.flags.contains(LLKHF_INJECTED) {
        if g.armed() {
            cancel_tap();
        }
        return false;
    }
    if route_chord(kb, vk, down) {
        cancel_tap();
        return true;
    }
    if !matches!(vk, 0x31..=0x39) && vk != VK_LWIN.0 && vk != VK_RWIN.0 {
        if g.armed() {
            cancel_tap();
        }
        return false;
    }
    let revision = shared.policy.load(Ordering::Acquire);
    if revision & 31 == 0 {
        g.reset();
        GESTURE.set(g);
        stop_mouse_watch();
        return false;
    }
    let win = pressed(VK_LWIN) || pressed(VK_RWIN);
    let action = g.route(revision, vk, down, win, modifier_is_down());
    GESTURE.set(g);
    if !g.armed() {
        stop_mouse_watch();
    }
    match action {
        Action::Pass => false,
        Action::Suppress => true,
        Action::ArmMouse => {
            start_mouse_watch();
            false
        }
        Action::Launcher | Action::Slot(_) => {
            let Ok(guard) = shared.sender.try_lock() else {
                return false;
            };
            let Some(tx) = guard.as_ref() else {
                return false;
            };
            if let Action::Slot(slot) = action {
                if !mask_start(None) || tx.send(slot).is_err() {
                    return false;
                }
                crate::wake::signal();
                g.consume(slot);
                GESTURE.set(g);
                true
            } else if mask_start(Some(vk)) {
                let _ = tx.send(LAUNCHER);
                crate::wake::signal();
                true
            } else {
                false
            }
        }
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: lparam is a valid KBDLLHOOKSTRUCT for HC_ACTION.
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if dispatch(kb, matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)) {
            return LRESULT(1);
        }
    }
    // SAFETY: unhandled events always reach the next listener.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
