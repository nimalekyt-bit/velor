use core_types::{PhysicalRect, WindowId};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUNDSMALL, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmSetWindowAttribute,
    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, RegisterClassExW, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetWindowPos, ShowWindow, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

pub struct LiveThumbnail {
    handle: isize,
}

impl LiveThumbnail {
    pub fn attach(host: &ThumbnailOverlayHost, source_id: WindowId) -> Option<Self> {
        let src = HWND(source_id.0 as *mut std::ffi::c_void);
        Self::register(host.hwnd(), src)
    }

    pub fn register(dest_hwnd: HWND, source_hwnd: HWND) -> Option<Self> {
        // SAFETY: Registering DWM thumbnail handle between two valid HWNDs.
        unsafe {
            DwmRegisterThumbnail(dest_hwnd, source_hwnd)
                .ok()
                .map(|h| Self { handle: h })
        }
    }

    #[must_use]
    pub fn query_source_size(&self) -> Option<(i32, i32)> {
        // SAFETY: Querying source dimensions of an active DWM thumbnail handle.
        let sz = unsafe { DwmQueryThumbnailSourceSize(self.handle).ok()? };
        (sz.cx > 0 && sz.cy > 0).then_some((sz.cx, sz.cy))
    }

    pub fn update(&self, dest: PhysicalRect, opacity: u8, visible: bool) -> bool {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_OPACITY
                | DWM_TNP_VISIBLE
                | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT {
                left: dest.left,
                top: dest.top,
                right: dest.right,
                bottom: dest.bottom,
            },
            rcSource: RECT::default(),
            opacity,
            fVisible: BOOL::from(visible),
            fSourceClientAreaOnly: BOOL(0),
        };
        // SAFETY: Updating DWM thumbnail destination & visibility on a live handle.
        unsafe { DwmUpdateThumbnailProperties(self.handle, &props).is_ok() }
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

/// Click-through, non-activating Win32 host HWND without `WS_EX_NOREDIRECTIONBITMAP`
/// so `DwmRegisterThumbnail` composites cleanly over our frosted preview card.
pub struct ThumbnailOverlayHost {
    hwnd: HWND,
}

impl ThumbnailOverlayHost {
    pub fn create(bounds: PhysicalRect) -> Result<Self, String> {
        // SAFETY: Registering minimal click-through popup class & creating overlay HWND.
        unsafe {
            let hinst = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class_name = w!("VelorThumbOverlayHost");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(thumb_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);
            let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT;
            let hwnd = CreateWindowExW(
                ex,
                class_name,
                w!("VelorThumb"),
                WS_POPUP,
                bounds.left,
                bounds.top,
                bounds.width().max(1),
                bounds.height().max(1),
                None,
                None,
                hinst,
                None,
            )
            .map_err(|e| e.to_string())?;

            let corner = DWMWCP_ROUNDSMALL.0 as u32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const corner).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            Ok(Self { hwnd })
        }
    }

    #[must_use]
    pub const fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn set_bounds(&self, bounds: PhysicalRect) {
        // SAFETY: Repositioning owned topmost thumbnail overlay HWND without activation.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                bounds.left,
                bounds.top,
                bounds.width().max(1),
                bounds.height().max(1),
                SWP_NOACTIVATE,
            );
        }
    }

    pub fn show(&self) {
        // SAFETY: Showing owned overlay HWND without stealing focus.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }

    pub fn hide(&self) {
        // SAFETY: Hiding owned overlay HWND.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for ThumbnailOverlayHost {
    fn drop(&mut self) {
        // SAFETY: Destroying owned overlay HWND on cleanup.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn thumb_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Standard Win32 default window procedure fallback.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
