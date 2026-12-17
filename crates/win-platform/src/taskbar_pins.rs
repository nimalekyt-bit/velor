use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::icons::lnk_resolver::{is_shortcut_file, resolve_shortcut_target};

#[must_use]
pub fn read_windows_taskbar_pins() -> Vec<String> {
    let Ok(appdata) = std::env::var("APPDATA") else {
        return Vec::new();
    };
    let dir = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Internet Explorer")
        .join("Quick Launch")
        .join("User Pinned")
        .join("TaskBar");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut lnk_paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_shortcut_file(p))
        .collect();
    lnk_paths.sort();

    let mut seen = HashSet::new();
    let mut pins = Vec::new();
    for lnk in lnk_paths {
        let Some(target) = resolve_shortcut_target(&lnk) else {
            continue;
        };
        let target_path = Path::new(&target);
        let is_exe = target_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        let is_velor = target_path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("velor.exe"));
        if !is_exe || is_velor || !target_path.exists() {
            continue;
        }
        let key = target.to_lowercase();
        if seen.insert(key) {
            pins.push(target);
        }
    }
    pins
}
