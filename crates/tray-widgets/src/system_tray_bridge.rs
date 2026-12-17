use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use win_platform::taskbar_hider::find_explorer_taskbar;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, GetWindowThreadProcessId, HWND_BROADCAST,
    HWND_TOPMOST, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW, SendNotifyMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, TranslateMessage, WM_APP, WM_CONTEXTMENU, WM_COPYDATA,
    WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_USER, WNDCLASSEXW, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

pub use crate::tray_protocol::TrayIconEntry;
use crate::tray_protocol::{
    NotifyIconData32, SHELL_TRAY_SIGNATURE, ShellTrayDataHeader, TrayStore,
};

const WM_BRIDGE_QUIT: u32 = WM_APP + 1;
const NIN_SELECT: u32 = WM_USER;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayBridgeStatus {
    pub active_icons: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayClickKind {
    LeftClick,
    DoubleClick,
    RightClick,
}

struct BridgeWindowContext {
    store: Arc<Mutex<TrayStore>>,
    explorer_hwnd: isize,
    self_hwnd: isize,
}

pub struct SystemTrayBridge {
    store: Arc<Mutex<TrayStore>>,
    proxy_hwnd: Arc<Mutex<Option<isize>>>,
    thread: Option<JoinHandle<()>>,
    enabled: bool,
}

impl SystemTrayBridge {
    #[must_use]
    pub fn start(enabled: bool) -> Self {
        let store = Arc::new(Mutex::new(TrayStore::new()));
        let proxy_hwnd = Arc::new(Mutex::new(None));
        if !enabled {
            return Self {
                store,
                proxy_hwnd,
                thread: None,
                enabled: false,
            };
        }

        let thread_store = Arc::clone(&store);
        let thread_hwnd = Arc::clone(&proxy_hwnd);
        let handle = std::thread::Builder::new()
            .name("velor-tray-bridge".to_owned())
            .spawn(move || run_proxy_thread(thread_store, thread_hwnd))
            .ok();

        Self {
            store,
            proxy_hwnd,
            thread: handle,
            enabled: true,
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> Vec<TrayIconEntry> {
        let mut guard = self.store.lock().expect("tray store lock");
        guard.prune_dead_windows();
        guard.visible_snapshot()
    }

    #[must_use]
    pub fn active_count(&self) -> usize {
        self.store.lock().expect("tray store lock").visible_count()
    }

    pub fn request_rescan(&self) {
        if self.enabled {
            broadcast_taskbar_created();
        }
    }

    pub fn send_click(entry: &TrayIconEntry, kind: TrayClickKind, screen_x: i32, screen_y: i32) {
        if entry.hwnd_raw == 0 || entry.callback_msg == 0 {
            return;
        }
        let hwnd = HWND(entry.hwnd_raw as *mut core::ffi::c_void);
        let mut pid = 0_u32;
        // SAFETY: Granting foreground rights to tray icon owner and forwarding native mouse/shell notifications.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 {
                let _ = AllowSetForegroundWindow(pid);
            }
            let _ = SetForegroundWindow(hwnd);
            if entry.version >= 4 {
                let coords = ((screen_y as u16 as usize) << 16) | (screen_x as u16 as usize);
                let msg = match kind {
                    TrayClickKind::LeftClick | TrayClickKind::DoubleClick => NIN_SELECT,
                    TrayClickKind::RightClick => WM_CONTEXTMENU,
                };
                let lparam = ((entry.uid as usize) << 16) | (msg as usize);
                let _ = PostMessageW(
                    hwnd,
                    entry.callback_msg,
                    WPARAM(coords),
                    LPARAM(lparam as isize),
                );
            } else {
                let uid = WPARAM(entry.uid as usize);
                match kind {
                    TrayClickKind::LeftClick => {
                        let _ = PostMessageW(
                            hwnd,
                            entry.callback_msg,
                            uid,
                            LPARAM(WM_LBUTTONDOWN as isize),
                        );
                        let _ = PostMessageW(
                            hwnd,
                            entry.callback_msg,
                            uid,
                            LPARAM(WM_LBUTTONUP as isize),
                        );
                    }
                    TrayClickKind::DoubleClick => {
                        let _ = PostMessageW(
                            hwnd,
                            entry.callback_msg,
                            uid,
                            LPARAM(WM_LBUTTONDBLCLK as isize),
                        );
                        let _ = PostMessageW(
                            hwnd,
                            entry.callback_msg,
                            uid,
                            LPARAM(WM_LBUTTONUP as isize),
                        );
                    }
                    TrayClickKind::RightClick => {
                        let _ = PostMessageW(
                            hwnd,
                            entry.callback_msg,
                            uid,
                            LPARAM(WM_RBUTTONDOWN as isize),
                        );
                        let _ = PostMessageW(
                            hwnd,
                            entry.callback_msg,
                            uid,
                            LPARAM(WM_RBUTTONUP as isize),
                        );
                    }
                }
            }
        }
    }
}

impl Drop for SystemTrayBridge {
    fn drop(&mut self) {
        if let Some(raw) = *self.proxy_hwnd.lock().expect("proxy hwnd lock") {
            let hwnd = HWND(raw as *mut core::ffi::c_void);
            // SAFETY: Signalling background proxy loop to destroy its window and exit cleanly.
            unsafe {
                let _ = PostMessageW(hwnd, WM_BRIDGE_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn broadcast_taskbar_created() {
    static MSG_ID: OnceLock<u32> = OnceLock::new();
    // SAFETY: Async broadcast of standard Windows shell TaskbarCreated message.
    unsafe {
        let msg = *MSG_ID.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
        if msg != 0 {
            let _ = SendNotifyMessageW(HWND_BROADCAST, msg, WPARAM(0), LPARAM(0));
        }
    }
}

fn run_proxy_thread(store: Arc<Mutex<TrayStore>>, proxy_slot: Arc<Mutex<Option<isize>>>) {
    let explorer_hwnd = find_explorer_taskbar().map_or(0, |h| h.0 as isize);
    // SAFETY: Creating hidden proxy Shell_TrayWnd window on its own dedicated message loop thread.
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return;
        };
        let cls = w!("Shell_TrayWnd");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proxy_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        let _ = CreateWindowExW(
            Default::default(),
            w!("TrayNotifyWnd"),
            w!(""),
            WS_CHILD,
            0,
            0,
            0,
            0,
            hwnd,
            None,
            hinst,
            None,
        );

        let ctx = Box::new(BridgeWindowContext {
            store,
            explorer_hwnd,
            self_hwnd: hwnd.0 as isize,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        *proxy_slot.lock().expect("proxy slot lock") = Some(hwnd.0 as isize);
        broadcast_taskbar_created();

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        *proxy_slot.lock().expect("proxy slot lock") = None;
        let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut BridgeWindowContext;
        if !ptr.is_null() {
            drop(Box::from_raw(ptr));
        }
    }
}

unsafe extern "system" fn proxy_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_BRIDGE_QUIT {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return LRESULT(0);
    }
    if msg == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const BridgeWindowContext };
    if msg == WM_COPYDATA && !ptr.is_null() {
        let ctx = unsafe { &*ptr };
        let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
        if cds.dwData == 1 && !cds.lpData.is_null() && cds.cbData >= 8 + 152 {
            let hdr = unsafe { &*(cds.lpData as *const ShellTrayDataHeader) };
            if hdr.signature == SHELL_TRAY_SIGNATURE {
                let payload_len =
                    (cds.cbData as usize - 8).min(std::mem::size_of::<NotifyIconData32>());
                let mut nid = NotifyIconData32::default();
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        (cds.lpData as *const u8).add(8),
                        (&raw mut nid).cast::<u8>(),
                        payload_len,
                    );
                }
                ctx.store
                    .lock()
                    .expect("tray store lock")
                    .apply_notify_message(hdr.dw_message, &nid);
            }
        }
        if ctx.explorer_hwnd != 0 && ctx.explorer_hwnd != ctx.self_hwnd {
            let target = HWND(ctx.explorer_hwnd as *mut core::ffi::c_void);
            return unsafe { SendMessageW(target, WM_COPYDATA, wparam, lparam) };
        }
        return LRESULT(1);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
