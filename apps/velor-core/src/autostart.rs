use std::path::Path;

pub fn build_autostart_command(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.display())
}

pub fn ensure_watchdog_spawned(spawned: &mut bool) {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if *spawned {
        return;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let wd = dir.join("velor-watchdog.exe");
        if !wd.exists() {
            tracing::warn!(path = %wd.display(), "velor-watchdog.exe missing next to velor.exe");
            return;
        }
        if std::process::Command::new(wd)
            .arg("--parent-pid")
            .arg(std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
            .spawn()
            .is_ok()
        {
            *spawned = true;
        }
    }
}
