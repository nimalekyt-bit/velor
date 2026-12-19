use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFolderConfig {
    pub label: String,
    pub folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size_label: String,
    pub modified_secs: u64,
}

#[must_use]
pub fn default_downloads_dir() -> Option<PathBuf> {
    let profile = std::env::var_os("USERPROFILE")?;
    let path = PathBuf::from(profile).join("Downloads");
    path.is_dir().then_some(path)
}

#[must_use]
pub fn scan_stack_entries(folder: &Path, limit: usize) -> Vec<StackEntry> {
    let Ok(rd) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let Ok(meta) = item.metadata() else {
            continue;
        };
        let is_dir = meta.is_dir();
        let modified_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let size_label = if is_dir {
            "Folder".to_owned()
        } else {
            format_size_label(meta.len())
        };
        entries.push(StackEntry {
            name,
            path: item.path(),
            is_dir,
            size_label,
            modified_secs,
        });
    }
    entries.sort_by(|a, b| {
        b.modified_secs
            .cmp(&a.modified_secs)
            .then(a.name.cmp(&b.name))
    });
    entries.truncate(limit);
    entries
}

#[must_use]
pub fn format_size_label(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{} KB", (bytes + 512) / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_file_sizes_human_readably() {
        assert_eq!(format_size_label(42), "42 B");
        assert_eq!(format_size_label(2048), "2 KB");
        assert_eq!(format_size_label(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_size_label(2 * 1024 * 1024 * 1024), "2.0 GB");
    }
}
