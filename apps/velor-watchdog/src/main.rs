#![windows_subsystem = "windows"]

use clap::Parser;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};

#[derive(Debug, Parser)]
#[command(name = "velor-watchdog")]
struct Args {
    #[arg(long)]
    parent_pid: Option<u32>,
    #[arg(long)]
    lease: Option<String>,
    #[arg(long)]
    restore_now: bool,
}

fn main() {
    win_platform::dpi::enable_per_monitor_dpi_v2();
    let args = Args::parse();
    if args.restore_now {
        let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
        win_platform::appbar::restore_default_work_area();
        return;
    }
    let Some(pid) = args.parent_pid else {
        return;
    };

    if let Some(id) = args.lease {
        if win_platform::watchdog::supervise(pid, &id).is_err() {
            std::process::exit(1);
        }
        return;
    }
    // SAFETY: Waiting on parent process handle and restoring Windows taskbar if parent exits unexpectedly.
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
    }
    // A legacy watcher must never restore over an already active newer shell.
    if let Ok(Some(_owner)) = win_platform::shell_owner::ShellOwner::claim() {
        let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
        win_platform::appbar::restore_default_work_area();
    }
}
