use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetKeyboardLayout, GetKeyboardLayoutList, HKL, INPUT, INPUT_0,
    INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KLF_SETFORPROCESS, SendInput, VK_LWIN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputLayoutSnapshot {
    pub short_tag: String,
}

fn hkl_to_tag(hkl: HKL) -> String {
    let lang_id = (hkl.0 as usize & 0xFFFF) as u32;
    let mut buf = [0_u16; 16];
    // SAFETY: Querying ISO 639-1 language tag for a valid Windows LANGID.
    let len = unsafe { GetLocaleInfoW(lang_id, LOCALE_SISO639LANGNAME, Some(&mut buf)) };
    if len > 1 {
        String::from_utf16_lossy(&buf[..(len - 1) as usize]).to_uppercase()
    } else {
        "EN".to_owned()
    }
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
        InputLayoutSnapshot {
            short_tag: hkl_to_tag(hkl),
        }
    }
}

/// Zero-allocation HKL poll: returns `Some` only when the foreground thread's
/// active keyboard layout actually changed since `last_hkl`.
pub fn read_keyboard_layout_cached(last_hkl: &mut isize) -> Option<InputLayoutSnapshot> {
    // SAFETY: Querying foreground window's active HKL; only resolves tag on change.
    unsafe {
        let fg = GetForegroundWindow();
        let tid = if fg.is_invalid() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let hkl = GetKeyboardLayout(tid);
        let raw = hkl.0 as isize;
        if raw == 0 || raw == *last_hkl {
            return None;
        }
        *last_hkl = raw;
        Some(InputLayoutSnapshot {
            short_tag: hkl_to_tag(hkl),
        })
    }
}

/// Switches the active input layout to the next installed HKL using explicit
/// `WM_INPUTLANGCHANGEREQUEST` (avoiding Win11 double-toggle bugs with Alt+Shift).
/// Returns the target short ISO tag (e.g. `"EN"` / `"RU"`) for instant UI feedback.
pub fn cycle_keyboard_layout() -> Option<String> {
    // SAFETY: Enumerating installed HKLs and requesting the next layout on the foreground window.
    unsafe {
        let fg = GetForegroundWindow();
        let tid = if fg.is_invalid() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let current = GetKeyboardLayout(tid);
        let count = GetKeyboardLayoutList(None);
        if count >= 2 {
            let mut list = vec![HKL::default(); count as usize];
            let filled = GetKeyboardLayoutList(Some(&mut list)) as usize;
            if filled >= 2 {
                let list = &list[..filled];
                let idx = list.iter().position(|&h| h == current).unwrap_or(0);
                let next = list[(idx + 1) % list.len()];
                let _ = ActivateKeyboardLayout(next, KLF_SETFORPROCESS);
                let posted = !fg.is_invalid()
                    && PostMessageW(
                        fg,
                        WM_INPUTLANGCHANGEREQUEST,
                        WPARAM(0),
                        LPARAM(next.0 as isize),
                    )
                    .is_ok();
                if posted {
                    return Some(hkl_to_tag(next));
                }
            }
        }
        // Fallback for elevated/UWP windows or systems where PostMessageW is declined: Win+Space (Win10/11 default).
        send_win_space();
        None
    }
}

unsafe fn send_win_space() {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_LWIN,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_SPACE,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_SPACE,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_LWIN,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    // SAFETY: Caller guarantees SendInput is invoked safely with a static virtual-key sequence.
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}
