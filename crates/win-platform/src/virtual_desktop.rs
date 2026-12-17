use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};

pub fn is_window_on_current_desktop(hwnd: HWND) -> Option<bool> {
    // SAFETY: Querying standard documented IVirtualDesktopManager COM interface.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mgr: IVirtualDesktopManager =
            CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).ok()?;
        mgr.IsWindowOnCurrentVirtualDesktop(hwnd)
            .ok()
            .map(|b| b.as_bool())
    }
}
