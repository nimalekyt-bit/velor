//! Lightweight cached detector for active screenshot and screen-recording tools.
//! Used to automatically drop `WDA_EXCLUDEFROMCAPTURE` and fall back to wallpaper
//! refraction so Velor remains visible in screenshots and video without feedback loops.
use std::time::{Duration, Instant};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

const POLL_INTERVAL: Duration = Duration::from_millis(1200);

#[must_use]
pub fn is_capture_tool_name(exe_name: &str) -> bool {
    let lower = exe_name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "screenclippinghost.exe"
            | "snippingtool.exe"
            | "sharex.exe"
            | "greenshot.exe"
            | "lightshot.exe"
            | "flameshot.exe"
            | "picpick.exe"
            | "obs64.exe"
            | "obs32.exe"
            | "streamlabs obs.exe"
            | "bandicam.exe"
            | "bdcam.exe"
            | "action.exe"
            | "action_x64.exe"
            | "fraps.exe"
            | "camtasia.exe"
            | "screenrec.exe"
    )
}

#[derive(Default)]
pub struct CaptureToolWatch {
    active: bool,
    last_check: Option<Instant>,
}

impl CaptureToolWatch {
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    pub fn poll(&mut self, now: Instant) -> bool {
        if self
            .last_check
            .is_some_and(|t| now.duration_since(t) < POLL_INTERVAL)
        {
            return false;
        }
        self.last_check = Some(now);
        let next = scan_processes();
        let changed = next != self.active;
        self.active = next;
        changed
    }
}

fn scan_processes() -> bool {
    let mut pids = [0_u32; 1024];
    let mut needed = 0_u32;
    // SAFETY: Standard Win32 process enumeration into a stack buffer.
    let ok = unsafe { EnumProcesses(pids.as_mut_ptr(), size_of_val(&pids) as u32, &mut needed) };
    if ok.is_err() {
        return false;
    }
    let count = (needed as usize / size_of::<u32>()).min(pids.len());
    let mut buf = [0_u16; 260];
    for &pid in &pids[..count] {
        if pid == 0 {
            continue;
        }
        // SAFETY: Limited query handle is always closed before continuing the loop.
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                continue;
            };
            let mut len = buf.len() as u32;
            let got = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            );
            let _ = CloseHandle(handle);
            if got.is_ok() && len > 0 {
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                let base = full.rsplit(['\\', '/']).next().unwrap_or(&full);
                if is_capture_tool_name(base) {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_common_screenshot_and_recording_tools() {
        assert!(is_capture_tool_name("ScreenClippingHost.exe"));
        assert!(is_capture_tool_name("OBS64.EXE"));
        assert!(is_capture_tool_name("ShareX.exe"));
        assert!(!is_capture_tool_name("explorer.exe"));
        assert!(!is_capture_tool_name("Code.exe"));
    }
}
