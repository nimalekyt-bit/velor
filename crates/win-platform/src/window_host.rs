mod shortcuts;
use core_types::PhysicalRect;
pub(crate) use shortcuts::refresh_shortcuts;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetActiveWindow, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT,
    TrackMouseEvent, VK_ESCAPE,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, CS_HREDRAW, CS_VREDRAW, CreateWindowExW,
    DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_EXSTYLE, GWLP_USERDATA,
    GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, IDC_ARROW, LoadCursorW, MSG,
    PM_REMOVE, PeekMessageW, PostQuitMessage, RegisterClassExW, SW_HIDE, SW_SHOW,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, ShowWindow, SwitchToThisWindow,
    TranslateMessage, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_ACTIVATE, WM_CHAR, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DROPFILES, WM_ENDSESSION, WM_HOTKEY, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP,
    WM_WTSSESSION_CHANGE, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

#[derive(Debug, Clone)]
pub enum HostWindowEvent {
    CursorMoved(i32, i32),
    CursorLeft,
    LeftDown(i32, i32),
    LeftClick(i32, i32),
    MiddleClick(i32, i32),
    RightClick {
        local_x: i32,
        local_y: i32,
        screen_x: i32,
        screen_y: i32,
    },
    MouseWheel {
        x: i32,
        y: i32,
        delta: i16,
    },
    FocusLost,
    FilesDropped(Vec<String>),
    ExternalDragOver(i32, i32),
    ExternalDragLeave,
    ExternalDrop {
        paths: Vec<String>,
        x: i32,
        y: i32,
    },
    TouchReveal,
    DpiChanged(u32),
    KeyChar(char),
    KeyDown(u16),
    Hotkey(i32),
    DisplayChanged,
    SessionLocked(bool),
    Closed,
}

pub struct HostWindow {
    hwnd: HWND,
    has_ole_drop: bool,
    has_hotkeys: AtomicBool,
}

impl HostWindow {
    pub fn create(
        bounds: PhysicalRect,
        exclude_from_capture: bool,
        events: Sender<HostWindowEvent>,
    ) -> Result<Self, String> {
        Self::create_inner(bounds, exclude_from_capture, events, true, true)
    }

    pub fn create_no_activate(
        bounds: PhysicalRect,
        exclude_from_capture: bool,
        events: Sender<HostWindowEvent>,
    ) -> Result<Self, String> {
        Self::create_inner(bounds, exclude_from_capture, events, false, true)
    }

    pub fn create_popup(
        bounds: PhysicalRect,
        exclude_from_capture: bool,
        events: Sender<HostWindowEvent>,
    ) -> Result<Self, String> {
        Self::create_inner(bounds, exclude_from_capture, events, false, false)
    }

    fn create_inner(
        bounds: PhysicalRect,
        exclude_from_capture: bool,
        events: Sender<HostWindowEvent>,
        accept_drops: bool,
        no_activate: bool,
    ) -> Result<Self, String> {
        // SAFETY: Registering window class and creating a WS_EX_NOREDIRECTIONBITMAP popup window.
        unsafe {
            let hinst = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class_name = w!("VelorDockHostWindow");
            let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst.into(),
                hCursor: cursor,
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);

            let mut ex_style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
            if no_activate {
                ex_style |= WS_EX_NOACTIVATE;
            }
            let boxed = Box::into_raw(Box::new(events.clone()));

            let hwnd = CreateWindowExW(
                ex_style,
                class_name,
                w!("Velor"),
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

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, boxed as isize);

            let has_ole_drop = if accept_drops {
                let ok = crate::drop_target::register_drop_target(hwnd, events);
                if !ok {
                    DragAcceptFiles(hwnd, true);
                }
                ok
            } else {
                false
            };
            let host = Self {
                hwnd,
                has_ole_drop,
                has_hotkeys: AtomicBool::new(false),
            };
            host.set_exclude_from_capture(exclude_from_capture);
            if accept_drops {
                crate::input_locale::subscribe(host.hwnd);
            }
            Ok(host)
        }
    }

    #[must_use]
    pub const fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn set_input_transparent(&self) {
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, WS_EX_TRANSPARENT,
        };
        // SAFETY: change only the input style of this owned nonactivating surface.
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style | WS_EX_TRANSPARENT.0 as isize);
        }
    }

    pub fn set_exclude_from_capture(&self, exclude: bool) {
        let affinity = if exclude {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        // SAFETY: Setting display affinity on owned HWND.
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, affinity);
        }
    }

    pub fn show(&self) {
        // SAFETY: Showing owned popup window without stealing focus.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }

    pub fn show_activated(&self) {
        // SAFETY: Attaching momentarily to the foreground thread ensures focus succeeds from WS_EX_NOACTIVATE bars.
        unsafe {
            let _ = AllowSetForegroundWindow(u32::MAX);
            let fg = GetForegroundWindow();
            let fg_tid = if fg.0.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg, None)
            };
            let cur_tid = GetCurrentThreadId();
            let attached = fg_tid != 0
                && fg_tid != cur_tid
                && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = BringWindowToTop(self.hwnd);
            if !SetForegroundWindow(self.hwnd).as_bool() {
                SwitchToThisWindow(self.hwnd, true);
            }
            let _ = SetActiveWindow(self.hwnd);
            let _ = SetFocus(self.hwnd);
            if attached {
                let _ = AttachThreadInput(cur_tid, fg_tid, false);
            }
        }
    }

    pub fn hide(&self) {
        // SAFETY: Hiding owned popup window.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn set_mouse_capture(&self, capture: bool) {
        // SAFETY: Capturing or releasing mouse input for owned HWND during drag.
        unsafe {
            if capture {
                SetCapture(self.hwnd);
            } else {
                let _ = ReleaseCapture();
            }
        }
    }

    pub fn move_to(&self, x: i32, y: i32) {
        // SAFETY: Repositioning owned HWND without resizing or stealing focus.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    pub fn set_bounds(&self, bounds: PhysicalRect) {
        // SAFETY: Repositioning and resizing owned HWND.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                bounds.left,
                bounds.top,
                bounds.width().max(1),
                bounds.height().max(1),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }

    pub fn pump_messages(&self) -> bool {
        let mut msg = MSG::default();
        // SAFETY: Standard non-blocking Win32 message pump for current thread.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    return false;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        true
    }
}

impl Drop for HostWindow {
    fn drop(&mut self) {
        if self.has_hotkeys.load(Ordering::Relaxed) {
            shortcuts::stop();
            crate::session_watcher::unregister_session_notifications(self.hwnd);
        }
        if self.has_ole_drop {
            crate::drop_target::revoke_drop_target(self.hwnd);
        }
        // SAFETY: Cleaning up GWLP_USERDATA sender and destroying owned HWND.
        unsafe {
            let ptr =
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0) as *mut Sender<HostWindowEvent>;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if crate::input_locale::observe(msg, wparam) {
        return LRESULT(0);
    }
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_NCHITTEST {
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, HTTRANSPARENT, WS_EX_TRANSPARENT,
        };
        if unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } & WS_EX_TRANSPARENT.0 as isize != 0 {
            return LRESULT(HTTRANSPARENT as isize);
        }
    }
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Sender<HostWindowEvent> };
    if msg == WM_ENDSESSION && wparam.0 != 0 {
        if crate::taskbar_hider::was_taskbar_hidden() {
            let _ = crate::taskbar_hider::restore_explorer_taskbar();
            crate::appbar::restore_default_work_area();
        }
        if !ptr.is_null() {
            let tx = unsafe { &*ptr };
            let _ = tx.send(HostWindowEvent::Closed);
        }
        return LRESULT(0);
    }
    if !ptr.is_null() {
        let tx = unsafe { &*ptr };
        if msg == crate::popup_events::DISMISS {
            let _ = tx.send(HostWindowEvent::FocusLost);
            return LRESULT(0);
        }
        if let Some(res) = unsafe { dispatch_wnd_msg(hwnd, msg, wparam, lparam, tx) } {
            return res;
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe fn dispatch_wnd_msg(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    tx: &Sender<HostWindowEvent>,
) -> Option<LRESULT> {
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    if dispatch_pointer_event(hwnd, msg, wparam, tx) {
        return Some(LRESULT(0));
    }
    match msg {
        WM_MOUSEMOVE => {
            unsafe { track_mouse_leave(hwnd) };
            let _ = tx.send(HostWindowEvent::CursorMoved(x, y));
        }
        WM_MOUSELEAVE => {
            let _ = tx.send(HostWindowEvent::CursorLeft);
        }
        WM_LBUTTONDOWN => {
            unsafe { focus_if_activatable(hwnd) };
            let _ = tx.send(HostWindowEvent::LeftDown(x, y));
        }
        WM_LBUTTONUP => {
            let _ = tx.send(HostWindowEvent::LeftClick(x, y));
        }
        WM_MBUTTONUP => {
            let _ = tx.send(HostWindowEvent::MiddleClick(x, y));
        }
        WM_RBUTTONUP => {
            let mut pt = POINT { x, y };
            unsafe {
                let _ = ClientToScreen(hwnd, &mut pt);
            }
            let _ = tx.send(HostWindowEvent::RightClick {
                local_x: x,
                local_y: y,
                screen_x: pt.x,
                screen_y: pt.y,
            });
        }
        WM_MOUSEWHEEL => {
            let mut pt = POINT { x, y };
            unsafe {
                let _ = ScreenToClient(hwnd, &mut pt);
            }
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            let _ = tx.send(HostWindowEvent::MouseWheel {
                x: pt.x,
                y: pt.y,
                delta,
            });
        }
        WM_ACTIVATE if (wparam.0 & 0xFFFF) == 0 => {
            let _ = tx.send(HostWindowEvent::FocusLost);
        }
        WM_DROPFILES => {
            let paths =
                unsafe { crate::drop_target::collect_dropped_paths(HDROP(wparam.0 as *mut _)) };
            if !paths.is_empty() {
                let _ = tx.send(HostWindowEvent::FilesDropped(paths));
            }
            return Some(LRESULT(0));
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
            if (ex & WS_EX_NOACTIVATE.0) == 0 {
                let _ = tx.send(HostWindowEvent::Closed);
            } else {
                let _ = tx.send(HostWindowEvent::KeyDown(VK_ESCAPE.0));
            }
        }
        WM_DPICHANGED => {
            let _ = tx.send(HostWindowEvent::DpiChanged((wparam.0 & 0xFFFF) as u32));
        }
        WM_DESTROY => {
            let _ = tx.send(HostWindowEvent::Closed);
            unsafe { PostQuitMessage(0) };
            return Some(LRESULT(0));
        }
        _ => dispatch_key_or_sys_msg(msg, wparam, tx),
    }
    None
}

unsafe fn track_mouse_leave(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe {
        let _ = TrackMouseEvent(&mut tme);
    }
}

unsafe fn focus_if_activatable(hwnd: HWND) {
    unsafe {
        if (GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0) == 0 {
            let _ = SetFocus(hwnd);
        }
    }
}

fn dispatch_pointer_event(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    tx: &Sender<HostWindowEvent>,
) -> bool {
    let Some(action) = crate::touch_input::decode_pointer_msg(hwnd, msg, wparam) else {
        return false;
    };
    match action {
        crate::touch_input::PointerAction::Down(px, py) => {
            let _ = tx.send(HostWindowEvent::TouchReveal);
            let _ = tx.send(HostWindowEvent::LeftDown(px, py));
        }
        crate::touch_input::PointerAction::Move(px, py) => {
            let _ = tx.send(HostWindowEvent::TouchReveal);
            let _ = tx.send(HostWindowEvent::CursorMoved(px, py));
        }
        crate::touch_input::PointerAction::Up(px, py) => {
            let _ = tx.send(HostWindowEvent::LeftClick(px, py));
        }
    }
    true
}

fn dispatch_key_or_sys_msg(msg: u32, wparam: WPARAM, tx: &Sender<HostWindowEvent>) {
    match msg {
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32)
                && !ch.is_control()
            {
                let _ = tx.send(HostWindowEvent::KeyChar(ch));
            }
        }
        WM_KEYDOWN => {
            if let Some(code) = crate::touch_input::decode_nav_keydown(wparam.0 as u16) {
                let _ = tx.send(HostWindowEvent::KeyDown(code));
            }
        }
        WM_HOTKEY if !crate::watchdog::revoked() => {
            let _ = tx.send(HostWindowEvent::Hotkey(wparam.0 as i32));
        }
        WM_DISPLAYCHANGE => {
            let _ = tx.send(HostWindowEvent::DisplayChanged);
        }
        WM_WTSSESSION_CHANGE => {
            if wparam.0 == 7 {
                let _ = tx.send(HostWindowEvent::SessionLocked(true));
            } else if wparam.0 == 8 {
                let _ = tx.send(HostWindowEvent::SessionLocked(false));
            }
        }
        _ => {}
    }
}
