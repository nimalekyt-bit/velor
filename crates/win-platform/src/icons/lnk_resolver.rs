use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
    STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{Interface, PCWSTR};

#[must_use]
pub fn is_shortcut_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
}

#[must_use]
pub fn resolve_shortcut_target(path: &Path) -> Option<String> {
    if !is_shortcut_file(path) {
        return None;
    }
    let wide_lnk: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: Loading a .lnk file via COM IShellLinkW + IPersistFile on current thread.
    unsafe {
        struct Apartment;
        impl Drop for Apartment {
            fn drop(&mut self) {
                // SAFETY: only balance successful initialization on this thread.
                unsafe { windows::Win32::System::Com::CoUninitialize() }
            }
        }
        let _apartment = CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .is_ok()
            .then_some(())
            .map(|_| Apartment);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        persist.Load(PCWSTR(wide_lnk.as_ptr()), STGM_READ).ok()?;
        let mut target_buf = [0_u16; 260];
        link.GetPath(&mut target_buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let len = target_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(target_buf.len());
        let resolved = String::from_utf16_lossy(&target_buf[..len]);
        (!resolved.is_empty()).then_some(resolved)
    }
}
