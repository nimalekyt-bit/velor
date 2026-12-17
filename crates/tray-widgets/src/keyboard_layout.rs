use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputLayoutSnapshot {
    pub short_tag: String,
}

#[must_use]
pub fn read_keyboard_layout() -> InputLayoutSnapshot {
    // SAFETY: Querying foreground window's active HKL and its ISO 639-1 tag.
    unsafe {
        let fg = GetForegroundWindow();
        let tid = if fg.is_invalid() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let hkl = GetKeyboardLayout(tid);
        let lang_id = (hkl.0 as usize & 0xFFFF) as u32;
        let mut buf = [0_u16; 16];
        let len = GetLocaleInfoW(lang_id, LOCALE_SISO639LANGNAME, Some(&mut buf));
        let tag = if len > 1 {
            String::from_utf16_lossy(&buf[..(len - 1) as usize]).to_uppercase()
        } else {
            "EN".to_owned()
        };
        InputLayoutSnapshot { short_tag: tag }
    }
}

pub fn cycle_keyboard_layout() {
    // SAFETY: Requesting next input language on the foreground window.
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.is_invalid() {
            let _ = PostMessageW(fg, WM_INPUTLANGCHANGEREQUEST, WPARAM(0x0002), LPARAM(0));
        }
    }
}
