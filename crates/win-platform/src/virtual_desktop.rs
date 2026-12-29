use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
mod status;
pub use status::{Status, Watch, snapshot};

/// One COM initialization and manager per scan, regardless of the window count.
pub(crate) struct DesktopFilter {
    manager: Option<IVirtualDesktopManager>,
    initialized: bool,
}

impl DesktopFilter {
    pub(crate) fn new() -> Self {
        // SAFETY: balanced on this thread. Already-initialized MTA can still query COM.
        unsafe {
            let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let manager = CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).ok();
            Self {
                manager,
                initialized,
            }
        }
    }

    pub(crate) fn contains(&self, hwnd: HWND) -> Option<bool> {
        // SAFETY: manager is used on its creating thread and stale HWNDs return failure.
        unsafe {
            self.manager
                .as_ref()?
                .IsWindowOnCurrentVirtualDesktop(hwnd)
                .ok()
                .map(|b| b.as_bool())
        }
    }
}

impl Drop for DesktopFilter {
    fn drop(&mut self) {
        drop(self.manager.take());
        if self.initialized {
            // SAFETY: S_OK and S_FALSE both require a matching CoUninitialize.
            unsafe { CoUninitialize() };
        }
    }
}

pub fn is_window_on_current_desktop(hwnd: HWND) -> Option<bool> {
    DesktopFilter::new().contains(hwnd)
}

pub fn show_task_view() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if [VK_LWIN, VK_RWIN, VK_CONTROL, VK_MENU, VK_SHIFT]
        .into_iter()
        .any(|k| unsafe { GetAsyncKeyState(k.0 as i32) < 0 })
    {
        return false;
    }
    let key = |vk, up| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                ..Default::default()
            },
        },
    };
    let input = [
        key(VK_LWIN, false),
        key(VK_TAB, false),
        key(VK_TAB, true),
        key(VK_LWIN, true),
    ];
    unsafe { SendInput(&input, size_of::<INPUT>() as i32) == 4 }
}
