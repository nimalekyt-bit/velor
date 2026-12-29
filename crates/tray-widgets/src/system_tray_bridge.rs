use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use win_platform::taskbar_hider::find_explorer_taskbar;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, GetWindowThreadProcessId, HWND_BROADCAST,
    HWND_TOPMOST, IsHungAppWindow, MSG, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SMTO_ABORTIFHUNG, SMTO_NORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SendMessageTimeoutW, SendNotifyMessageW, SetWindowLongPtrW, SetWindowPos, TranslateMessage,
    WM_APP, WM_CONTEXTMENU, WM_COPYDATA, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_USER, WNDCLASSEXW, WS_CHILD,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

pub use crate::tray_protocol::TrayIconEntry;
use crate::tray_protocol::{
    NotifyIconData32, SHELL_TRAY_SIGNATURE, ShellTrayDataHeader, TrayStore, prepare_notify_assets,
};

const WM_BRIDGE_QUIT: u32 = WM_APP + 1;
const WM_RESCAN: u32 = WM_APP + 2;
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

type AnchorSlot = Arc<Mutex<Option<(isize, u32, [i32; 4])>>>;

struct BridgeWindowContext {
    store: Arc<Mutex<TrayStore>>,
    visible_count: Arc<AtomicUsize>,
    last_clicked_rect: AnchorSlot,
    created_msg: u32,
}

pub struct SystemTrayBridge {
    store: Arc<Mutex<TrayStore>>,
    visible_count: Arc<AtomicUsize>,
    last_clicked_rect: AnchorSlot,
    proxy_hwnd: Arc<Mutex<Option<isize>>>,
    exited: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    enabled: bool,
}

impl SystemTrayBridge {
    #[must_use]
    pub fn start(enabled: bool) -> Self {
        let store = Arc::new(Mutex::new(TrayStore::new()));
        let visible_count = Arc::new(AtomicUsize::new(0));
        let last_clicked_rect = Arc::new(Mutex::new(None));
        let proxy_hwnd = Arc::new(Mutex::new(None));
        let exited = Arc::new(AtomicBool::new(true));
        if !enabled {
            return Self {
                store,
                visible_count,
                last_clicked_rect,
                proxy_hwnd,
                exited,
                thread: None,
                enabled: false,
            };
        }

        let t_store = Arc::clone(&store);
        let t_count = Arc::clone(&visible_count);
        let t_rect = Arc::clone(&last_clicked_rect);
        let t_hwnd = Arc::clone(&proxy_hwnd);
        let t_exited = Arc::new(AtomicBool::new(false));
        let t_exited_clone = Arc::clone(&t_exited);
        let handle = std::thread::Builder::new()
            .name("velor-tray-bridge".to_owned())
            .spawn(move || {
                run_proxy_thread(t_store, t_count, t_rect, t_hwnd);
                t_exited_clone.store(true, Ordering::Release);
            })
            .ok();

        Self {
            store,
            visible_count,
            last_clicked_rect,
            proxy_hwnd,
            exited: t_exited,
            thread: handle,
            enabled: true,
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> Vec<TrayIconEntry> {
        let mut guard = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.prune_dead_windows();
        self.visible_count
            .store(guard.visible_count(), Ordering::Relaxed);
        guard.visible_snapshot()
    }

    #[must_use]
    pub fn active_count(&self) -> usize {
        self.visible_count.load(Ordering::Relaxed)
    }

    pub fn set_click_anchor(&self, hwnd_raw: isize, uid: u32, rect_px: [i32; 4]) {
        *self
            .last_clicked_rect
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((hwnd_raw, uid, rect_px));
    }

    pub fn request_rescan(&self) {
        if self.enabled
            && let Some(raw) = *self
                .proxy_hwnd
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            // SAFETY: queue work on our own proxy thread. Do not broadcast on the render thread.
            unsafe {
                let _ = PostMessageW(HWND(raw as _), WM_RESCAN, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn send_click(entry: &TrayIconEntry, kind: TrayClickKind, screen_x: i32, screen_y: i32) {
        if entry.hwnd_raw == 0 {
            return;
        }
        let hwnd = HWND(entry.hwnd_raw as *mut core::ffi::c_void);
        // SAFETY: Allowing background tray owners to raise windows/menus and posting standard tray msgs.
        unsafe {
            // The callback HWND can be a hidden event sink, never show it.
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || entry.callback_msg == 0 || IsHungAppWindow(hwnd).as_bool() {
                return;
            }
            let _ = AllowSetForegroundWindow(pid);
            if entry.version >= 4 {
                post_v4_click(hwnd, entry, kind, screen_x, screen_y);
            } else {
                post_legacy_click(hwnd, entry, kind);
            }
        }
    }
}

unsafe fn post_v4_click(
    hwnd: HWND,
    entry: &TrayIconEntry,
    kind: TrayClickKind,
    screen_x: i32,
    screen_y: i32,
) {
    let coords = ((screen_y as u16 as usize) << 16) | (screen_x as u16 as usize);
    let post = |m: u32| {
        let lp = ((entry.uid as usize) << 16) | (m as usize);
        unsafe {
            let _ = PostMessageW(
                hwnd,
                entry.callback_msg,
                WPARAM(coords),
                LPARAM(lp as isize),
            );
        }
    };
    match kind {
        TrayClickKind::LeftClick => {
            post(WM_MOUSEMOVE);
            post(WM_LBUTTONDOWN);
            post(WM_LBUTTONUP);
            post(NIN_SELECT);
        }
        TrayClickKind::DoubleClick => {
            post(WM_LBUTTONDBLCLK);
            post(WM_LBUTTONUP);
            post(NIN_SELECT);
        }
        TrayClickKind::RightClick => {
            post(WM_RBUTTONDOWN);
            post(WM_RBUTTONUP);
            post(WM_CONTEXTMENU);
        }
    }
}

unsafe fn post_legacy_click(hwnd: HWND, entry: &TrayIconEntry, kind: TrayClickKind) {
    let uid = WPARAM(entry.uid as usize);
    let post = |m: u32| unsafe {
        let _ = PostMessageW(hwnd, entry.callback_msg, uid, LPARAM(m as isize));
    };
    match kind {
        TrayClickKind::LeftClick => {
            post(WM_MOUSEMOVE);
            post(WM_LBUTTONDOWN);
            post(WM_LBUTTONUP);
        }
        TrayClickKind::DoubleClick => {
            post(WM_LBUTTONDBLCLK);
            post(WM_LBUTTONUP);
        }
        TrayClickKind::RightClick => {
            post(WM_RBUTTONDOWN);
            post(WM_RBUTTONUP);
        }
    }
}

impl Drop for SystemTrayBridge {
    fn drop(&mut self) {
        if let Some(raw) = *self
            .proxy_hwnd
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            let hwnd = HWND(raw as *mut core::ffi::c_void);
            // SAFETY: Signalling background proxy loop to destroy its window and exit cleanly.
            unsafe {
                let _ = PostMessageW(hwnd, WM_BRIDGE_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = self.thread.take() {
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(350);
            while !self.exited.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            if self.exited.load(Ordering::Acquire) {
                let _ = handle.join();
            }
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

fn run_proxy_thread(
    store: Arc<Mutex<TrayStore>>,
    visible_count: Arc<AtomicUsize>,
    last_clicked_rect: AnchorSlot,
    proxy_slot: Arc<Mutex<Option<isize>>>,
) {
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
            visible_count,
            last_clicked_rect,
            created_msg: RegisterWindowMessageW(w!("TaskbarCreated")),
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
        *proxy_slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(hwnd.0 as isize);
        broadcast_taskbar_created();

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        *proxy_slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut BridgeWindowContext;
        if !ptr.is_null() {
            drop(Box::from_raw(ptr));
        }
    }
}

unsafe fn query_anchor_rect(ctx: &BridgeWindowContext, cds: &COPYDATASTRUCT) -> Option<LRESULT> {
    if cds.lpData.is_null() || cds.cbData < 24 {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(cds.lpData.cast::<u8>(), cds.cbData as usize) };
    let dw_msg = i32::from_ne_bytes(slice[0..4].try_into().ok()?);
    if dw_msg != 1 && dw_msg != 2 {
        return None;
    }
    let (anchor_hwnd, anchor_uid, rect) = (*ctx.last_clicked_rect.lock().ok()?)?;
    let mut matched = false;
    for off in [8_usize, 12, 16] {
        if off + 8 <= slice.len() {
            let h = i32::from_ne_bytes(slice[off..off + 4].try_into().ok()?) as isize;
            let u = u32::from_ne_bytes(slice[off + 4..off + 8].try_into().ok()?);
            if h == anchor_hwnd && u == anchor_uid {
                matched = true;
                break;
            }
        }
        if off + 12 <= slice.len() {
            let h = isize::from_ne_bytes(slice[off..off + 8].try_into().ok()?);
            let u = u32::from_ne_bytes(slice[off + 8..off + 12].try_into().ok()?);
            if h == anchor_hwnd && u == anchor_uid {
                matched = true;
                break;
            }
        }
    }
    if !matched {
        return None;
    }
    let (x, y) = if dw_msg == 1 {
        (rect[0], rect[1])
    } else {
        (rect[2], rect[3])
    };
    let packed = (((y as u16) as usize) << 16) | ((x as u16) as usize);
    Some(LRESULT(packed as isize))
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
    if !ptr.is_null() && handle_rescan(hwnd, msg, unsafe { (*ptr).created_msg }) {
        return LRESULT(0);
    }
    if msg == WM_COPYDATA && !ptr.is_null() && lparam.0 != 0 {
        let ctx = unsafe { &*ptr };
        let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
        if cds.dwData == 1 && !cds.lpData.is_null() && cds.cbData >= 8 + 152 {
            let hdr = unsafe { &*(cds.lpData as *const ShellTrayDataHeader) };
            if hdr.signature == SHELL_TRAY_SIGNATURE {
                let len = (cds.cbData as usize - 8).min(std::mem::size_of::<NotifyIconData32>());
                let mut nid = NotifyIconData32::default();
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        (cds.lpData as *const u8).add(8),
                        (&raw mut nid).cast::<u8>(),
                        len,
                    );
                }
                let assets = prepare_notify_assets(hdr.dw_message, &nid);
                let mut guard = ctx
                    .store
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.apply_notify_message(hdr.dw_message, &nid, assets);
                ctx.visible_count
                    .store(guard.visible_count(), Ordering::Relaxed);
            }
        } else if cds.dwData == 3
            && let Some(res) = unsafe { query_anchor_rect(ctx, cds) }
        {
            return res;
        }
        // A cached HWND may be stale after Explorer restarts. The lookup
        // excludes our proxy and resolves the shell on the current desktop.
        if let Some(target) = find_explorer_taskbar()
            && target != hwnd
        {
            let mut result = 0_usize;
            let ok = unsafe {
                SendMessageTimeoutW(
                    target,
                    WM_COPYDATA,
                    wparam,
                    lparam,
                    SMTO_ABORTIFHUNG | SMTO_NORMAL,
                    200,
                    Some(&mut result),
                )
            };
            return if ok.0 != 0 {
                LRESULT(result as isize)
            } else {
                LRESULT(1)
            };
        }
        return LRESULT(1);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn handle_rescan(hwnd: HWND, msg: u32, created: u32) -> bool {
    if msg != WM_RESCAN && (created == 0 || msg != created) {
        return false;
    }
    // SAFETY: Our hidden window needs to remain discoverable after Explorer
    // has recreated the taskbar. Only our explicit request broadcasts.
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    if msg == WM_RESCAN {
        broadcast_taskbar_created();
    }
    true
}
