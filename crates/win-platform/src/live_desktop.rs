use core_types::PhysicalRect;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumWindows, FindWindowExW, FindWindowW,
    GetClassNameW, GetForegroundWindow, HWND_TOP, RegisterClassExW, SMTO_NORMAL, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SendMessageTimeoutW, SetWindowPos, ShowWindow, WNDCLASSEXW,
    WS_CHILD, WS_CLIPSIBLINGS, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_VISIBLE,
};
use windows::core::w;

struct DesktopLayer {
    parent: HWND,
    insert_after: HWND,
    mode: &'static str,
}

pub struct LiveDesktopHost {
    hwnd: HWND,
    mode: &'static str,
}

impl LiveDesktopHost {
    pub fn create(bounds: PhysicalRect) -> Result<Self, String> {
        let Some(layer) = find_desktop_layer() else {
            return Err("WorkerW desktop layer not found".to_owned());
        };
        let mut pt = POINT {
            x: bounds.left,
            y: bounds.top,
        };
        // SAFETY: Converting virtual screen origin into desktop parent client coordinates for any monitor layout.
        let (rel_x, rel_y) = unsafe {
            if ScreenToClient(layer.parent, &mut pt).as_bool() {
                (pt.x, pt.y)
            } else {
                (bounds.left, bounds.top)
            }
        };
        let w = bounds.width().max(1);
        let h = bounds.height().max(1);
        // SAFETY: Creating a WS_EX_NOREDIRECTIONBITMAP child surface positioned directly above static wallpaper
        // and behind desktop icons (supports both classic Win10/11 WorkerW and Win11 24H2+ Raised Desktop).
        unsafe {
            let hinst = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class_name = w!("VelorLiveDesktopHost");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(live_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name,
                w!("VelorLiveWallpaper"),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                rel_x,
                rel_y,
                w,
                h,
                layer.parent,
                None,
                hinst,
                None,
            )
            .map_err(|e| e.to_string())?;
            let _ = SetWindowPos(
                hwnd,
                layer.insert_after,
                rel_x,
                rel_y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(Self {
                hwnd,
                mode: layer.mode,
            })
        }
    }

    #[must_use]
    pub const fn hwnd(&self) -> HWND {
        self.hwnd
    }

    #[must_use]
    pub const fn layer_mode(&self) -> &'static str {
        self.mode
    }
}

impl Drop for LiveDesktopHost {
    fn drop(&mut self) {
        // SAFETY: Destroying owned live wallpaper child HWND.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn find_desktop_layer() -> Option<DesktopLayer> {
    // SAFETY: Standard Win32 Progman 0x052C spawn message covering both Win10/11 classic and Win11 24H2+ Raised Desktop.
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        let mut _res = 0_usize;
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0xD),
            LPARAM(0x1),
            SMTO_NORMAL,
            400,
            Some(&mut _res),
        );
        // Classic Win10 / Win11 22H2-23H2: top-level WorkerW sibling behind the one hosting SHELLDLL_DefView.
        let mut found = HWND::default();
        let ptr = (&raw mut found).cast::<std::ffi::c_void>();
        let _ = EnumWindows(Some(enum_workerw_proc), LPARAM(ptr as isize));
        if !found.0.is_null() {
            return Some(DesktopLayer {
                parent: found,
                insert_after: HWND_TOP,
                mode: "classic-workerw",
            });
        }
        // Windows 11 24H2 / 25H2 / 26H2 Raised Desktop: Progman owns SHELLDLL_DefView (icons) and WorkerW (static wallpaper).
        // Inserting our child into Progman right AFTER SHELLDLL_DefView places it between icons and static wallpaper.
        let child_shell =
            FindWindowExW(progman, None, w!("SHELLDLL_DefView"), None).unwrap_or_default();
        if !child_shell.0.is_null() {
            return Some(DesktopLayer {
                parent: progman,
                insert_after: child_shell,
                mode: "win11-raised-progman",
            });
        }
        Some(DesktopLayer {
            parent: progman,
            insert_after: HWND_TOP,
            mode: "progman-fallback",
        })
    }
}

unsafe extern "system" fn enum_workerw_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let shell = FindWindowExW(hwnd, None, w!("SHELLDLL_DefView"), None).unwrap_or_default();
        if !shell.0.is_null() {
            let next_worker = FindWindowExW(None, hwnd, w!("WorkerW"), None).unwrap_or_default();
            if !next_worker.0.is_null() {
                let out = &mut *(lparam.0 as *mut HWND);
                *out = next_worker;
                return BOOL(0);
            }
        }
    }
    BOOL(1)
}

unsafe extern "system" fn live_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Standard default message handler for passive desktop wallpaper surface.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Returns `(is_desktop_foreground, left_button_down)` for desktop-only click/drag wallpaper effects.
#[must_use]
pub fn desktop_interaction_state() -> (bool, bool) {
    use std::cell::Cell;
    thread_local! {
        static FG_CACHE: Cell<(isize, bool)> = const { Cell::new((0, false)) };
    }
    const PROGMAN: &[u16] = &[
        b'P' as u16,
        b'r' as u16,
        b'o' as u16,
        b'g' as u16,
        b'm' as u16,
        b'a' as u16,
        b'n' as u16,
    ];
    const WORKERW: &[u16] = &[
        b'W' as u16,
        b'o' as u16,
        b'r' as u16,
        b'k' as u16,
        b'e' as u16,
        b'r' as u16,
        b'W' as u16,
    ];
    const DEFVIEW: &[u16] = &[
        b'S' as u16,
        b'H' as u16,
        b'E' as u16,
        b'L' as u16,
        b'L' as u16,
        b'D' as u16,
        b'L' as u16,
        b'L' as u16,
        b'_' as u16,
        b'D' as u16,
        b'e' as u16,
        b'f' as u16,
        b'V' as u16,
        b'i' as u16,
        b'e' as u16,
        b'w' as u16,
    ];
    const LISTVIEW: &[u16] = &[
        b'S' as u16,
        b'y' as u16,
        b's' as u16,
        b'L' as u16,
        b'i' as u16,
        b's' as u16,
        b't' as u16,
        b'V' as u16,
        b'i' as u16,
        b'e' as u16,
        b'w' as u16,
        b'3' as u16,
        b'2' as u16,
    ];
    // SAFETY: Read-only Win32 foreground class check and primary mouse button query.
    unsafe {
        let fg = GetForegroundWindow();
        let fg_id = fg.0 as isize;
        let is_desktop = if fg_id == 0 {
            false
        } else {
            FG_CACHE.with(|cache| {
                let (cached_hwnd, cached_desktop) = cache.get();
                if cached_hwnd == fg_id {
                    return cached_desktop;
                }
                let mut buf = [0_u16; 32];
                let len = GetClassNameW(fg, &mut buf) as usize;
                let cls = &buf[..len];
                let hit = cls == PROGMAN || cls == WORKERW || cls == DEFVIEW || cls == LISTVIEW;
                cache.set((fg_id, hit));
                hit
            })
        };
        let lbtn_down =
            is_desktop && (GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16 & 0x8000) != 0;
        (is_desktop, lbtn_down)
    }
}

/// Cheap foreground HWND token so callers can invalidate occlusion caches immediately on window switch.
#[must_use]
pub fn foreground_window_token() -> isize {
    // SAFETY: Read-only Win32 handle lookup.
    unsafe { GetForegroundWindow().0 as isize }
}

/// Plays the standard non-blocking Windows information chime (e.g. timer completion).
pub fn play_alert_chime() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBeep(u_type: u32) -> i32;
    }
    // SAFETY: Documented user32 call with MB_ICONINFORMATION (0x40), completely non-blocking.
    unsafe {
        let _ = MessageBeep(0x40);
    }
}
