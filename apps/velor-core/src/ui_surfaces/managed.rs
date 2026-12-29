use super::UiSurfaces;
pub(super) fn open_external(s: &mut UiSurfaces) -> bool {
    use std::io::Write;
    if let Some(child) = s.warm.as_mut()
        && child.try_wait().ok() == Some(None)
        && child
            .stdin
            .as_mut()
            .is_some_and(|pipe| pipe.write_all(b"open\n").is_ok())
    {
        return true;
    }
    let Ok(path) = std::env::current_exe() else {
        return false;
    };
    s.warm = std::process::Command::new(path.with_file_name("velor-settings.exe"))
        .env("VELOR_MANAGED_SETTINGS", "1")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .ok();
    s.warm.is_some()
}
