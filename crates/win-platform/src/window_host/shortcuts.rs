use super::HostWindow;
use std::sync::atomic::Ordering;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_F11,
    VK_F12, VK_SPACE,
};
impl HostWindow {
    pub fn register_global_hotkeys(&self) {
        // SAFETY: Register diagnostic shortcuts on our own window.
        unsafe {
            let _ = RegisterHotKey(
                self.hwnd,
                2,
                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                u32::from(VK_F12.0),
            );
            let _ = RegisterHotKey(
                self.hwnd,
                3,
                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                u32::from(VK_F11.0),
            );
        }
        let _ = crate::session_watcher::register_session_notifications(self.hwnd);
        self.has_hotkeys.store(true, Ordering::Relaxed);
    }

    pub fn set_spotlight_shortcut(
        &self,
        shortcut: core_types::SpotlightShortcut,
        registered: bool,
    ) -> bool {
        use core_types::SpotlightShortcut::{AltSpace, CtrlAltSpace, Disabled};
        // SAFETY: The event loop owns this window and reserves id 1 for Spotlight.
        unsafe {
            if registered {
                let _ = UnregisterHotKey(self.hwnd, 1);
            }
            let modifiers = match shortcut {
                Disabled => return false,
                AltSpace => MOD_ALT,
                CtrlAltSpace => MOD_CONTROL | MOD_ALT,
            };
            RegisterHotKey(
                self.hwnd,
                1,
                modifiers | MOD_NOREPEAT,
                u32::from(VK_SPACE.0),
            )
            .is_ok()
        }
    }
}
