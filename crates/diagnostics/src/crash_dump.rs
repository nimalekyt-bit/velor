use std::path::{Path, PathBuf};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::Debug::{
    MINIDUMP_TYPE, MiniDumpWithDataSegs, MiniDumpWriteDump,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};
use windows::core::PCWSTR;

pub fn install_panic_handler<F>(crashes_dir: PathBuf, on_fatal: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::create_dir_all(&crashes_dir);
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let dump_path = crashes_dir.join(format!("velor_{ts}.dmp"));
        let _ = write_minidump(&dump_path);
        on_fatal();
        default_hook(info);
    }));
}

pub fn write_minidump(path: &Path) -> std::io::Result<()> {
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

        let ok = MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            hfile,
            MINIDUMP_TYPE(MiniDumpWithDataSegs.0),
            None,
            None,
            None,
        );
        let _ = CloseHandle(hfile);
        ok.map_err(|e| std::io::Error::other(e.to_string()))
    }
}
