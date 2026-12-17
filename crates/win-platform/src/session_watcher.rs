use windows::Win32::Foundation::HWND;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};

pub fn register_session_notifications(hwnd: HWND) -> bool {
    // SAFETY: Registering valid window handle for session lock/unlock/RDP events.
    unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION).is_ok() }
}

pub fn unregister_session_notifications(hwnd: HWND) {
    // SAFETY: Unregistering previously registered window handle.
    unsafe {
        let _ = WTSUnRegisterSessionNotification(hwnd);
    }
}
