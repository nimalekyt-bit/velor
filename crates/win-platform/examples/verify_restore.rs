use win_platform::window_tracker::{activate_or_toggle_app, snapshot_windows};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsIconic, IsWindowVisible};
fn main() {
    let snapshot = snapshot_windows(None, true);
    // A foreground handoff must be tested from the process that received the click.
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_NOREMOVE, PeekMessageW};
    // SAFETY: create this thread's queue before testing desktop commands.
    unsafe {
        let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
    }
    for key in std::env::args().skip(1) {
        let matches: Vec<_> = snapshot
            .windows
            .iter()
            .filter(|w| {
                std::path::Path::new(&w.exe_path)
                    .file_stem()
                    .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(&key))
            })
            .collect();
        println!("{key}: {} targets", matches.len());
        if let Some(w) = matches.first() {
            let hwnd = HWND(w.id.0 as _);
            // SAFETY: inspect a current user's desktop window chosen by executable name.
            unsafe {
                println!(
                    "handle={} fg={} pid={}",
                    w.id.0,
                    GetForegroundWindow().0 as isize,
                    w.pid
                );
                println!(
                    "before: visible={} minimized={} focus={}",
                    IsWindowVisible(hwnd).as_bool(),
                    IsIconic(hwnd).as_bool(),
                    GetForegroundWindow() == hwnd
                );
                if GetForegroundWindow() != hwnd || IsIconic(hwnd).as_bool() {
                    println!("accepted {}", activate_or_toggle_app(w.id, &w.exe_path));
                    println!("immediate focus {}", GetForegroundWindow() == hwnd);
                    for _ in 0..24 {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        win_platform::window_activate::finish_restore();
                    }
                }
                println!(
                    "after: visible={} minimized={} focus={}",
                    IsWindowVisible(hwnd).as_bool(),
                    IsIconic(hwnd).as_bool(),
                    GetForegroundWindow() == hwnd
                );
            }
        }
    }
}
