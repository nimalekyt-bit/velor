use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::core::PCWSTR;

#[must_use]
pub fn query_recycle_bin_count() -> u64 {
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Passing properly sized SHQUERYRBINFO and null path to query all recycle bins.
    let ok = unsafe { SHQueryRecycleBinW(PCWSTR::null(), &raw mut info).is_ok() };
    if ok {
        info.i64NumItems.max(0) as u64
    } else {
        0
    }
}

pub fn open_recycle_bin() {
    let _ = std::process::Command::new("explorer.exe")
        .arg("shell:RecycleBinFolder")
        .spawn();
}

pub fn empty_recycle_bin() {
    // SAFETY: Shows the native Windows confirmation dialog before emptying the recycle bin.
    unsafe {
        let _ = SHEmptyRecycleBinW(HWND::default(), PCWSTR::null(), 0);
    }
}
