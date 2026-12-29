//! Local names only. Never read file contents or traverse reparse points.
use super::{EntryTarget, SpotEntry};
use std::collections::VecDeque;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(PartialEq, Eq)]
pub(super) struct Document {
    title: String,
    path: String,
    folder: String,
}
impl Document {
    pub fn entry(&self, ru: bool) -> SpotEntry {
        SpotEntry {
            title: self.title.clone(),
            subtitle: self.folder.clone(),
            kind_tag: if ru {
                "Пробел · Просмотр"
            } else {
                "Space · Preview"
            }
            .into(),
            badge_color: [0.15, 0.54, 0.76],
            icon_path: None,
            target: EntryTarget::Path(self.path.clone()),
        }
    }
}
fn allowed(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "txt"
            | "md"
            | "pdf"
            | "docx"
            | "xlsx"
            | "pptx"
            | "odt"
            | "ods"
            | "csv"
            | "jpg"
            | "jpeg"
            | "png"
            | "webp"
            | "gif"
            | "bmp"
            | "mp4"
            | "mkv"
            | "mov"
            | "mp3"
            | "wav"
            | "flac"
    )
}
pub(super) fn scan() -> Vec<Document> {
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
        return vec![];
    };
    if !home.is_absolute() || home.to_string_lossy().starts_with(r"\\") {
        return vec![];
    }
    collect(["Desktop", "Documents", "Downloads"].map(|n| home.join(n)))
}
fn collect(roots: impl IntoIterator<Item = PathBuf>) -> Vec<Document> {
    let mut queue: VecDeque<_> = roots.into_iter().map(|p| (p, 0)).collect();
    let mut out = vec![];
    let mut remaining = 12_000usize;
    const SKIP: u32 = 0x2 | 0x4 | 0x400 | 0x1000;
    while let Some((folder, depth)) = queue.pop_front() {
        if remaining == 0 || out.len() >= 3000 {
            break;
        }
        if !std::fs::symlink_metadata(&folder)
            .is_ok_and(|m| m.is_dir() && m.file_attributes() & SKIP == 0)
        {
            continue;
        }
        let Ok(files) = std::fs::read_dir(&folder) else {
            continue;
        };
        for item in files.flatten() {
            if remaining == 0 || out.len() >= 3000 {
                break;
            }
            remaining -= 1;
            let Ok(meta) = item.metadata() else {
                continue;
            };
            if meta.file_attributes() & SKIP != 0 {
                continue;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            if name.starts_with(['.', '~']) {
                continue;
            }
            let path = item.path();
            if meta.is_dir() {
                if depth < 3 {
                    queue.push_back((path, depth + 1));
                }
            } else if meta.is_file()
                && allowed(&path)
                && let Some(raw) = path.to_str()
            {
                out.push(Document {
                    title: name,
                    path: raw.into(),
                    folder: folder
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                });
            }
        }
    }
    out.sort_by_cached_key(|d| d.title.to_lowercase());
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_document_extensions() {
        for name in ["a.exe", "a.pdf.lnk", "a.docm", "a.bat", "readme"] {
            assert!(!allowed(Path::new(name)));
        }
        assert!(allowed(Path::new("План.PDF")));
    }
    #[test]
    fn duplicate_names_and_depth() {
        let dir = std::env::temp_dir().join(format!(
            "velor-doc-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("a/b/c/d")).unwrap();
        for name in [
            "a/report.txt",
            "report.txt",
            "~draft.txt",
            "a/b/c/d/deep.txt",
            "run.exe",
        ] {
            std::fs::write(dir.join(name), []).unwrap();
        }
        let result = collect([dir.clone()]);
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(result.len(), 2);
        assert_ne!(result[0].path, result[1].path);
    }
}
