use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW, DWMWA_BORDER_COLOR, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowLongW, SetWindowPos, WS_CAPTION, WS_SYSMENU, WS_THICKFRAME,
};

/// Enables native Windows 11 Acrylic blur-behind, dark mode, smooth rounded corners,
/// and full-window DWM composition for a frameless translucent settings window.
pub fn apply_dwm_acrylic_glass(hwnd_raw: isize) -> bool {
    if hwnd_raw == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
    // SAFETY: Configuring documented DWM attributes on a caller-owned valid HWND.
    unsafe {
        // Keep the client box stable across Tao style changes and DWM recalculation.
        let _ = windows::Win32::UI::Shell::SetWindowSubclass(hwnd, Some(full_client), 0x564c52, 0);
        // Acrylic covers non-client margins too. Supply client resize grips in WebView.
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let next = style & !(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0);
        if next != style {
            SetWindowLongW(hwnd, GWL_STYLE, next as i32);
        }
        // SetWindowLongW only changes the stored style bits. Until a non-client
        // frame recalculation, DWM can keep the old rectangular client frame and
        // its WebView child paints through the intended rounded corners.
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        // DWMWA_COLOR_NONE removes the native accent stroke while preserving
        // the resize border, DWM shadow and rounded corner clipping on Win11.
        const NO_BORDER: u32 = 0xffff_fffe;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            std::ptr::from_ref(&NO_BORDER).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            std::mem::size_of_val(&round) as u32,
        );
        // Keep the documented DWM path as fallback on systems without a
        // tintable acrylic compositor or with transparency disabled.
        if clear_acrylic(hwnd) {
            return true;
        }
        // DWMSBT_TRANSIENTWINDOW = true Acrylic frosted blur-behind on Windows 11 22H2–26H2.
        let backdrop: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const backdrop).cast(),
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        )
        .is_ok()
    }
}

unsafe extern "system" fn full_client(
    hwnd: HWND,
    msg: u32,
    wp: windows::Win32::Foundation::WPARAM,
    lp: windows::Win32::Foundation::LPARAM,
    id: usize,
    _data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{IsZoomed, WM_NCCALCSIZE, WM_NCDESTROY};
    // SAFETY: installed only on the owning UI thread. The proposed rect is
    // already the entire window for both WM_NCCALCSIZE forms. Preserve native
    // maximise work-area handling and release the callback before destruction.
    unsafe {
        // A frameless WebView supplies its own caption buttons.
        if msg == windows::Win32::UI::WindowsAndMessaging::WM_NCPAINT {
            return windows::Win32::Foundation::LRESULT(0);
        }
        if msg == WM_NCCALCSIZE && !IsZoomed(hwnd).as_bool() {
            return windows::Win32::Foundation::LRESULT(0);
        }
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(full_client), id);
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

// Resolve the optional API at runtime so older Windows versions still start.
fn clear_acrylic(hwnd: HWND) -> bool {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::core::w;
    #[repr(C)]
    struct Policy {
        state: u32,
        flags: u32,
        tint: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        key: u32,
        data: *const Policy,
        size: usize,
    }
    type Apply = unsafe extern "system" fn(HWND, *const Attribute) -> i32;
    // SAFETY: user32 is loaded for this window's lifetime. The synchronous
    // call borrows two C-layout records only until it returns.
    unsafe {
        let Ok(user) = GetModuleHandleW(w!("user32.dll")) else {
            return false;
        };
        let Some(proc) = GetProcAddress(user, windows::core::s!("SetWindowCompositionAttribute"))
        else {
            return false;
        };
        let apply = std::mem::transmute::<unsafe extern "system" fn() -> isize, Apply>(proc);
        let policy = Policy {
            state: 4,
            flags: 0,
            tint: 0x272e2016,
            animation: 0,
        };
        let attr = Attribute {
            key: 19,
            data: &policy,
            size: std::mem::size_of::<Policy>(),
        };
        apply(hwnd, &attr) != 0
    }
}
