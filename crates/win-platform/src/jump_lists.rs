use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentTarget {
    pub label: String,
    pub path: String,
}

pub fn open_target_default(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()?;
    Ok(())
}

#[must_use]
pub fn read_recent_files_for_app(exe_path: &str, limit: usize) -> Vec<RecentTarget> {
    if exe_path.starts_with("velor:") || limit == 0 {
        return Vec::new();
    }
    let stem = Path::new(exe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    let Some(filter) = app_recent_filter(&stem) else {
        return Vec::new();
    };
    let Some(recent_dir) = windows_recent_dir() else {
        return Vec::new();
    };
    let Ok(rd) = std::fs::read_dir(recent_dir) else {
        return Vec::new();
    };

    let mut lnks: Vec<(u64, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                return None;
            }
            let ts = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            Some((ts, p))
        })
        .collect();
    lnks.sort_by_key(|a| std::cmp::Reverse(a.0));

    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(limit);
    for (_, lnk_path) in lnks.into_iter().take(80) {
        let Some(target) = crate::icons::lnk_resolver::resolve_shortcut_target(&lnk_path) else {
            continue;
        };
        let tp = Path::new(&target);
        if !tp.exists() || !filter(tp) {
            continue;
        }
        if !seen.insert(target.to_lowercase()) {
            continue;
        }
        let label = tp
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&target)
            .to_owned();
        out.push(RecentTarget {
            label,
            path: target,
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

fn windows_recent_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let p = PathBuf::from(appdata).join(r"Microsoft\Windows\Recent");
    p.is_dir().then_some(p)
}

fn app_recent_filter(stem: &str) -> Option<fn(&Path) -> bool> {
    match stem {
        "code" | "cursor" | "devenv" | "idea64" | "notepad++" | "notepad" | "zed" | "windsurf" => {
            Some(is_code_or_dir)
        }
        "explorer" => Some(|p| p.is_dir()),
        "chrome" | "msedge" | "firefox" | "opera" | "brave" => Some(is_web_doc),
        "winword" | "excel" | "powerpnt" | "acrobat" | "sumatrapdf" => Some(is_office_doc),
        "vlc" | "mpv" | "potplayermini64" | "wmplayer" => Some(is_media_file),
        "photoshop" | "gimp" | "mspaint" | "figma" | "blender" => Some(is_design_file),
        _ => None,
    }
}

fn has_ext(p: &Path, exts: &[&str]) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn is_code_or_dir(p: &Path) -> bool {
    p.is_dir()
        || has_ext(
            p,
            &[
                "rs", "ts", "tsx", "js", "py", "json", "toml", "md", "txt", "html", "css", "c",
                "cpp", "h", "yaml", "yml", "ps1",
            ],
        )
}

fn is_web_doc(p: &Path) -> bool {
    has_ext(p, &["pdf", "html", "htm", "svg"])
}

fn is_office_doc(p: &Path) -> bool {
    has_ext(p, &["docx", "doc", "xlsx", "xls", "pptx", "pdf"])
}

fn is_media_file(p: &Path) -> bool {
    has_ext(p, &["mp4", "mkv", "mov", "avi", "mp3", "flac", "wav"])
}

fn is_design_file(p: &Path) -> bool {
    has_ext(p, &["png", "jpg", "jpeg", "webp", "psd", "svg", "blend"])
}
