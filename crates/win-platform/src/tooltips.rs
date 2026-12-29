//! Native event-driven tooltips. No Velor animation or polling is involved.
use core_types::PhysicalRect;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::{Controls::*, WindowsAndMessaging::*};
use windows::core::{PCWSTR, PWSTR};
pub struct Tooltips {
    hwnd: HWND,
    owner: HWND,
    text: Vec<Vec<u16>>,
}
impl Tooltips {
    pub fn create(owner: HWND) -> Option<Self> {
        unsafe {
            let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_WIN95_CLASSES,
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                TOOLTIPS_CLASSW,
                PCWSTR::null(),
                WINDOW_STYLE(WS_POPUP.0 | TTS_ALWAYSTIP),
                0,
                0,
                0,
                0,
                owner,
                None,
                None,
                None,
            )
            .ok()?;
            let _ = SendMessageW(hwnd, TTM_SETMAXTIPWIDTH, WPARAM(0), LPARAM(360));
            Some(Self {
                hwnd,
                owner,
                text: vec![],
            })
        }
    }
    pub fn hide(&self) {
        unsafe {
            let _ = SendMessageW(self.hwnd, TTM_POP, WPARAM(0), LPARAM(0));
        }
    }
    pub fn sync(&mut self, items: Vec<(PhysicalRect, String)>) {
        unsafe {
            for index in 0..self.text.len() {
                let info = self.info(index, PhysicalRect::default(), PWSTR::null());
                let _ = SendMessageW(
                    self.hwnd,
                    TTM_DELTOOLW,
                    WPARAM(0),
                    LPARAM((&info as *const TTTOOLINFOW) as isize),
                );
            }
            self.text.clear();
            for (rect, text) in items {
                self.text.push(text.encode_utf16().chain(Some(0)).collect());
                let index = self.text.len() - 1;
                let pointer = self.text[index].as_mut_ptr();
                let info = self.info(index, rect, PWSTR(pointer));
                let _ = SendMessageW(
                    self.hwnd,
                    TTM_ADDTOOLW,
                    WPARAM(0),
                    LPARAM((&info as *const TTTOOLINFOW) as isize),
                );
            }
        }
    }
    fn info(&self, index: usize, rect: PhysicalRect, text: PWSTR) -> TTTOOLINFOW {
        TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_SUBCLASS | TTF_TRANSPARENT,
            hwnd: self.owner,
            uId: index + 1,
            rect: RECT {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            },
            lpszText: text,
            ..Default::default()
        }
    }
}
impl Drop for Tooltips {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
