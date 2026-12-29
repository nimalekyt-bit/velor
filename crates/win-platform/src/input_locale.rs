use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    HSHELL_LANGUAGE, RegisterShellHookWindow, RegisterWindowMessageW,
};
use windows::core::w;
static MESSAGE: AtomicU32 = AtomicU32::new(0);
static REVISION: AtomicU64 = AtomicU64::new(0);
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}
pub fn subscribe(hwnd: HWND) {
    let message = unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) };
    if message != 0 && unsafe { RegisterShellHookWindow(hwnd) }.as_bool() {
        MESSAGE.store(message, Ordering::Release);
    }
}
pub(crate) fn observe(message: u32, value: WPARAM) -> bool {
    let expected = MESSAGE.load(Ordering::Acquire);
    if expected == 0 || message != expected {
        return false;
    }
    if value.0 as u32 == HSHELL_LANGUAGE {
        REVISION.fetch_add(1, Ordering::Release);
        crate::wake::signal();
    }
    true
}
