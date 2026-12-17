use std::path::Path;

pub fn build_autostart_command(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.display())
}
