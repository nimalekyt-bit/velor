use core_types::{PhysicalRect, WindowId};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmSetWindowAttribute,
    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_TRANSITIONS_FORCEDISABLED,
    DwmGetWindowAttribute, DwmIsCompositionEnabled,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    ANIMATIONINFO, GA_ROOTOWNER, GetAncestor, GetForegroundWindow, GetSystemMetrics,
    GetWindowDisplayAffinity, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    LWA_ALPHA, SM_REMOTESESSION, SPI_GETANIMATION, SPI_GETCLIENTAREAANIMATION,
    SetLayeredWindowAttributes, SystemParametersInfoW, WS_EX_LAYERED,
};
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
        Self::create_inner(bounds, false)
    }

    fn create_inner(bounds: PhysicalRect, flight: bool) -> Result<Self, String> {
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
            let mut ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT;
            if flight {
                // Layered plus transparent lets clicks reach windows in other processes.
                ex |= WS_EX_LAYERED;
            }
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

            let corner = DWMWCP_ROUND.0 as u32;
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

/// Native window positions are in physical desktop coordinates. Never use
/// GetWindowRect on a minimized window (it can return a position near -32000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowSample {
    pub pid: u32,
    pub minimized: bool,
    pub foreground: bool,
    pub bounds: Option<PhysicalRect>,
}

impl WindowSample {
    pub fn read(id: WindowId) -> Option<Self> {
        let hwnd = HWND(id.0 as *mut _);
        // SAFETY: all queries copy data to local variables. No window ownership
        // or state is changed; an invalidated handle aborts the animation.
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == std::process::id() || !IsWindowVisible(hwnd).as_bool() {
                return None;
            }
            let mut affinity = 0;
            if GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok() && affinity != 0 {
                return None;
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return None;
            }
            let minimized = IsIconic(hwnd).as_bool();
            let fg = GetForegroundWindow();
            let foreground = fg == hwnd || GetAncestor(fg, GA_ROOTOWNER) == hwnd;
            let bounds = if minimized {
                None
            } else {
                let mut r = RECT::default();
                if DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    (&raw mut r).cast(),
                    size_of::<RECT>() as u32,
                )
                .is_err()
                {
                    GetWindowRect(hwnd, &mut r).ok()?;
                }
                Some(PhysicalRect {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                })
            };
            Some(Self {
                pid,
                minimized,
                foreground,
                bounds,
            })
        }
    }
}

/// Both desktop animation options are user preferences. Query them only on
/// a dock action, never every render frame or for every enumerated window.
#[must_use]
pub fn window_motion_allowed() -> bool {
    let mut client = BOOL(0);
    let mut info = ANIMATIONINFO {
        cbSize: size_of::<ANIMATIONINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the two output buffers match the respective SPI_GET actions.
    unsafe {
        GetSystemMetrics(SM_REMOTESESSION) == 0
            && DwmIsCompositionEnabled().is_ok_and(|on| on.as_bool())
            && SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut client).cast()),
                Default::default(),
            )
            .is_ok()
            && client.as_bool()
            && SystemParametersInfoW(
                SPI_GETANIMATION,
                info.cbSize,
                Some((&raw mut info).cast()),
                Default::default(),
            )
            .is_ok()
            && info.iMinAnimate != 0
    }
}

/// Single disposable DWM thumbnail. The registration must drop before the host.
/// Opacity belongs to the layered window so fading cannot expose an opaque backing.
pub struct WindowFlight {
    thumb: LiveThumbnail,
    host: ThumbnailOverlayHost,
    shown: bool,
}

impl WindowFlight {
    pub fn new(id: WindowId, anchor: PhysicalRect) -> Option<Self> {
        let host = ThumbnailOverlayHost::create_inner(anchor, true).ok()?;
        // SAFETY: affect only our own initially invisible, nonactivating host.
        unsafe {
            let disabled = BOOL(1);
            let _ = DwmSetWindowAttribute(
                host.hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                (&raw const disabled).cast(),
                size_of::<BOOL>() as u32,
            );
            SetLayeredWindowAttributes(host.hwnd, COLORREF(0), 0, LWA_ALPHA).ok()?;
        }
        let thumb = LiveThumbnail::attach(&host, id)?;
        let (w, h) = thumb.query_source_size()?;
        if w < 32 || h < 24 {
            return None;
        }
        Some(Self {
            thumb,
            host,
            shown: false,
        })
    }

    pub fn present(&mut self, rect: PhysicalRect, opacity: u8) -> bool {
        let w = rect.width();
        let h = rect.height();
        if w < 1 || h < 1 {
            return false;
        }
        let local = PhysicalRect {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        // SAFETY: the owned host is never activated, and is created on this thread.
        unsafe {
            if SetWindowPos(
                self.host.hwnd,
                HWND_TOPMOST,
                rect.left,
                rect.top,
                w,
                h,
                SWP_NOACTIVATE,
            )
            .is_err()
                || !self.thumb.update(local, 255, true)
                || SetLayeredWindowAttributes(self.host.hwnd, COLORREF(0), opacity, LWA_ALPHA)
                    .is_err()
            {
                return false;
            }
        }
        if !self.shown && opacity > 0 {
            self.host.show();
            self.shown = true;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an interactive Windows desktop with DWM"]
    fn flight_accepts_hidden_dwm_source_without_showing_windows() {
        let rect = PhysicalRect {
            left: 0,
            top: 0,
            right: 320,
            bottom: 200,
        };
        let source = ThumbnailOverlayHost::create(rect).expect("hidden source");
        let mut visual = WindowFlight::new(WindowId(source.hwnd().0 as isize), rect)
            .expect("DWM thumbnail on layered host");
        assert!(visual.present(rect, 0));
        // SAFETY: handles live through this test; a zero-opacity sample never calls ShowWindow.
        unsafe {
            assert!(!IsWindowVisible(visual.host.hwnd()).as_bool());
            assert!(!IsWindowVisible(source.hwnd()).as_bool());
        }
    }
}
