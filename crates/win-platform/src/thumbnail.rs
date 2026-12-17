use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmRegisterThumbnail, DwmUnregisterThumbnail};

pub struct LiveThumbnail {
    handle: isize,
}

impl LiveThumbnail {
    pub fn register(dest_hwnd: HWND, source_hwnd: HWND) -> Option<Self> {
        // SAFETY: Registering DWM thumbnail handle between two valid HWNDs.
        unsafe {
            DwmRegisterThumbnail(dest_hwnd, source_hwnd)
                .ok()
                .map(|h| Self { handle: h })
        }
    }
}

impl Drop for LiveThumbnail {
    fn drop(&mut self) {
        // SAFETY: Unregistering previously registered DWM thumbnail handle.
        unsafe {
            let _ = DwmUnregisterThumbnail(self.handle);
        }
    }
}
