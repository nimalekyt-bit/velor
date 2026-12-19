use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION, MINIDUMP_TYPE, MiniDumpWithDataSegs,
    MiniDumpWriteDump, SetUnhandledExceptionFilter,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId,
};
use windows::core::PCWSTR;

type FatalCallback = Box<dyn Fn() + Send + Sync + 'static>;

static CRASH_DIR: OnceLock<PathBuf> = OnceLock::new();
static ON_FATAL: OnceLock<FatalCallback> = OnceLock::new();

pub fn install_panic_handler<F>(crashes_dir: PathBuf, on_fatal: F)
where
    F: Fn() + Send + Sync + 'static,
{
    install_crash_handlers(crashes_dir, on_fatal);
}

pub fn install_crash_handlers<F>(crashes_dir: PathBuf, on_fatal: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let _ = CRASH_DIR.set(crashes_dir.clone());
    let _ = ON_FATAL.set(Box::new(on_fatal));

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::create_dir_all(&crashes_dir);
        let ts = unix_ts();
        let report_path = crashes_dir.join(format!("velor_panic_{ts}.txt"));
        let bt = std::backtrace::Backtrace::force_capture();
        let _ = std::fs::write(&report_path, format!("{info}\n\n{bt}\n"));
        let dump_path = crashes_dir.join(format!("velor_{ts}.dmp"));
        let _ = write_minidump(&dump_path);
        if let Some(cb) = ON_FATAL.get() {
            cb();
        }
        default_hook(info);
    }));

    // SAFETY: Installing a process-wide unhandled SEH exception filter for crash minidumps.
    unsafe {
        let _ = SetUnhandledExceptionFilter(Some(velor_seh_filter));
    }
}

unsafe extern "system" fn velor_seh_filter(exception_info: *const EXCEPTION_POINTERS) -> i32 {
    if let Some(dir) = CRASH_DIR.get() {
        let _ = std::fs::create_dir_all(dir);
        let dump_path = dir.join(format!("velor_seh_{}.dmp", unix_ts()));
        let _ = write_minidump_with_exception(&dump_path, exception_info);
    }
    if let Some(cb) = ON_FATAL.get() {
        cb();
    }
    0 // EXCEPTION_CONTINUE_SEARCH
}

fn unix_ts() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn write_minidump(path: &Path) -> std::io::Result<()> {
    write_minidump_with_exception(path, std::ptr::null())
}

fn write_minidump_with_exception(
    path: &Path,
    exception_info: *const EXCEPTION_POINTERS,
) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{
        CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, FILE_SHARE_NONE,
    };

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: Creating a file handle with a valid null-terminated UTF-16 path and writing current process minidump.
    unsafe {
        let hfile = CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            None,
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
        .map_err(|e| std::io::Error::other(e.to_string()))?;

        let exc = if exception_info.is_null() {
            None
        } else {
            Some(MINIDUMP_EXCEPTION_INFORMATION {
                ThreadId: GetCurrentThreadId(),
                ExceptionPointers: exception_info.cast_mut(),
                ClientPointers: false.into(),
            })
        };
        let exc_ptr = exc.as_ref().map(std::ptr::from_ref);

        let ok = MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            hfile,
            MINIDUMP_TYPE(MiniDumpWithDataSegs.0),
            exc_ptr,
            None,
            None,
        );
        let _ = CloseHandle(hfile);
        ok.map_err(|e| std::io::Error::other(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_minidump_produces_valid_mdmp_header() {
        let path = std::env::temp_dir().join(format!("velor_dump_test_{}.dmp", std::process::id()));
        write_minidump(&path).expect("minidump write ok");
        let bytes = std::fs::read(&path).expect("read dump");
        let _ = std::fs::remove_file(&path);
        assert!(bytes.len() > 32);
        assert_eq!(&bytes[0..4], b"MDMP");
    }
}
