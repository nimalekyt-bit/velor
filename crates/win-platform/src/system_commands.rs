//! Explicit Spotlight actions on a dedicated dialog thread. No periodic work.
use core_types::WindowId;
use std::path::{Component, Path, Prefix};
use windows::Win32::Foundation::{BOOL, BOOLEAN, CloseHandle, HANDLE, HWND, LUID};
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_QUERY, TOKEN_STATISTICS, TokenStatistics,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Power::{IsPwrSuspendAllowed, SetSuspendState};
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows::Win32::System::Threading::{
    GetCurrentProcess, IsProcessCritical, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
    TerminateProcess,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, IDYES, IsWindowVisible, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONWARNING,
    MB_OK, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
};
use windows::core::{HSTRING, PWSTR, w};

#[derive(Clone, PartialEq, Eq)]
pub enum Request {
    Sleep,
    EmptyBin,
    End {
        id: WindowId,
        pid: u32,
        path: String,
    },
}

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: one owned process or token handle obtained from OpenProcess[Token].
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn protected_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "velor.exe"
        || name.starts_with("velor-")
        || matches!(
            name.as_str(),
            "explorer.exe"
                | "dwm.exe"
                | "winlogon.exe"
                | "wininit.exe"
                | "services.exe"
                | "svchost.exe"
                | "lsass.exe"
                | "csrss.exe"
                | "smss.exe"
                | "sihost.exe"
                | "shellhost.exe"
                | "shellexperiencehost.exe"
                | "startmenuexperiencehost.exe"
                | "applicationframehost.exe"
                | "taskmgr.exe"
                | "conhost.exe"
                | "runtimebroker.exe"
        )
}

fn under_windows(exe: &Path, windows_dir: &Path) -> bool {
    exe.to_string_lossy()
        .to_lowercase()
        .starts_with(&(windows_dir.to_string_lossy().to_lowercase() + r"\"))
}

/// Cheap prefilter used only when the user opens the process picker.
#[must_use]
pub fn candidate(id: WindowId, pid: u32, path: &str) -> bool {
    let p = Path::new(path);
    if pid <= 4
        || pid == std::process::id()
        || id.0 == 0
        || !p.is_absolute()
        || path.contains('/')
        || path.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        || !matches!(p.components().next(), Some(Component::Prefix(pre)) if matches!(pre.kind(), Prefix::Disk(_)))
        || p.components().any(|c| c == Component::ParentDir)
        || !p.extension().is_some_and(|s| s.eq_ignore_ascii_case("exe"))
        || p.file_name()
            .and_then(|s| s.to_str())
            .is_none_or(protected_name)
    {
        return false;
    }
    let mut dir = [0u16; 260];
    // SAFETY: local path buffer. Fail closed on errors or truncation.
    let n = unsafe { GetSystemWindowsDirectoryW(Some(&mut dir)) } as usize;
    n != 0
        && n < dir.len()
        && String::from_utf16(&dir[..n]).is_ok_and(|root| !under_windows(p, Path::new(&root)))
}

// Restrict actions to the current interactive logon. Different users, service accounts
// and UAC logons do not share its locally unique authentication identifier.
fn logon(process: HANDLE) -> Option<LUID> {
    let mut token = HANDLE::default();
    let mut stats = TOKEN_STATISTICS::default();
    let mut len = 0;
    // SAFETY: fixed-size TokenStatistics output, read-only token closed by Owned.
    unsafe {
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let token = Owned(token);
        GetTokenInformation(
            token.0,
            TokenStatistics,
            Some((&raw mut stats).cast()),
            size_of::<TOKEN_STATISTICS>() as u32,
            &mut len,
        )
        .ok()?;
    }
    (len as usize == size_of::<TOKEN_STATISTICS>()).then_some(stats.AuthenticationId)
}

fn same_app(process: HANDLE, id: WindowId, pid: u32, path: &str) -> bool {
    let hwnd = HWND(id.0 as _);
    let mut owner = 0;
    let mut critical = BOOL(1);
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: HWND belongs to the selected snapshot, and all process queries refer to the
    // *same open handle* retained across the dialog. Unknown status is never permission.
    unsafe {
        if !IsWindowVisible(hwnd).as_bool()
            || GetWindowThreadProcessId(hwnd, Some(&mut owner)) == 0
            || owner != pid
            || IsProcessCritical(process, &mut critical).is_err()
            || critical.as_bool()
            || QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_err()
        {
            return false;
        }
        let Some(current) = logon(GetCurrentProcess()) else {
            return false;
        };
        logon(process) == Some(current)
            && buf[..len as usize].iter().copied().eq(path.encode_utf16())
    }
}

fn confirmed(question: &str) -> bool {
    if question.trim().is_empty() || crate::watchdog::revoked() {
        return false;
    }
    let body = HSTRING::from(question);
    // SAFETY: an interactive dialog with No selected. No app state lock is held.
    let result = unsafe {
        MessageBoxW(
            None,
            &body,
            w!("Velor"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND,
        )
    };
    result == IDYES && !crate::watchdog::revoked()
}

fn end_app(id: WindowId, pid: u32, path: &str, question: &str) -> bool {
    if question.trim().is_empty() || !candidate(id, pid, path) {
        return false;
    }
    // SAFETY: retain exactly one handle for the candidate. A PID reused during confirmation
    // cannot redirect the action to a new process. No request for extra privileges.
    let Ok(handle) = (unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
            false,
            pid,
        )
    }) else {
        return false;
    };
    let handle = Owned(handle);
    if !same_app(handle.0, id, pid, path) {
        return false;
    }
    if !confirmed(&format!("{question}\n\n{path}\nPID {pid}")) {
        return true;
    }
    if !same_app(handle.0, id, pid, path) {
        return false;
    }
    // SAFETY: explicit Yes and revalidated visible noncritical app in this logon.
    unsafe { TerminateProcess(handle.0, 1).is_ok() }
}

fn empty_bin() -> bool {
    // SAFETY: fresh worker apartment; the Shell asks the user to confirm the deletion.
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return false;
        }
        crate::recycle_bin::empty_recycle_bin();
        CoUninitialize();
    }
    true
}

fn sleep(question: &str) -> bool {
    if !confirmed(question) {
        return true;
    }
    // SAFETY: explicit user action, no forced suspend, no disabling wake events.
    // If Windows denies suspend, report failure without changing any account rights.
    (unsafe {
        IsPwrSuspendAllowed().0 != 0 && SetSuspendState(BOOLEAN(0), BOOLEAN(0), BOOLEAN(0)).0 != 0
    }) || crate::window_tracker::power_dialog()
}

/// Called once from a worker. Neither input nor process identifiers come from a search string.
pub fn prompt(request: Request, question: &str, failure: &str) {
    if crate::watchdog::revoked() {
        return;
    }
    let done = match request {
        Request::Sleep => sleep(question),
        Request::EmptyBin => empty_bin(),
        Request::End { id, pid, path } => end_app(id, pid, &path, question),
    };
    if !done {
        let message = HSTRING::from(failure);
        // SAFETY: local HSTRING is kept until the dialog closes. No fallback executes a command.
        unsafe {
            let _ = MessageBoxW(
                None,
                &message,
                w!("Velor"),
                MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_and_shell_apps_cannot_be_targeted() {
        for name in [
            "velor.EXE",
            "Velor-settings.exe",
            "csrss.exe",
            "EXPLORER.EXE",
            "dwm.exe",
        ] {
            assert!(protected_name(name));
        }
        assert!(!protected_name("editor.exe"));
        let root = Path::new(r"C:\Windows");
        assert!(under_windows(
            Path::new(r"c:\WINDOWS\System32\Example.exe"),
            root
        ));
        assert!(!under_windows(
            Path::new(r"C:\WindowsApps\Editor.exe"),
            root
        ));
    }

    #[test]
    fn reject_missing_identity_and_nonlocal_targets_before_opening() {
        let app = r"C:\Apps\Notes.exe";
        assert!(!candidate(WindowId(0), 1123, app));
        assert!(!candidate(WindowId(1234), std::process::id(), app));
        assert!(!candidate(WindowId(1234), 4, app));
        for path in [
            r"\\server\Notes.exe",
            "Notes.exe",
            r"C:\notes.txt",
            r"C:\App\..\Notes.exe",
            "C:\\Apps\\a\u{202e}b.exe",
        ] {
            assert!(!candidate(WindowId(1234), 123, path));
        }
    }
}
