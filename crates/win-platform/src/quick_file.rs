//! Explicit Quick Look requests only. No shell handlers, indexer or fallback to network paths.
use crate::image_decode::preview::{Picture, decode};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;
use windows::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, GetDriveTypeW};
use windows::core::PCWSTR;

pub struct Preview {
    pub bytes: u64,
    pub body: Body,
}

pub enum Body {
    Metadata,
    Text(String),
    Picture(Picture),
}

const TEXT_LIMIT: u64 = 16 * 1024;
const PICTURE_LIMIT: u64 = 16 * 1024 * 1024;
// Reject reparse points, offline, recall-on-open, recall-on-data-access.
const SKIP: u32 = 0x400 | 0x1000 | 0x40000 | 0x400000;

fn disk_path(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    if bytes.len() < 4
        || bytes.len() > 4096
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || !matches!(bytes[2], b'\\' | b'/')
    {
        return false;
    }
    raw[3..].split(['\\', '/']).all(|s| {
        let name = s
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        !s.is_empty()
            && !s.ends_with(['.', ' '])
            && !s.contains(|c: char| {
                c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')
            })
            && !matches!(
                name.as_str(),
                "NUL" | "CON" | "CONIN$" | "CONOUT$" | "PRN" | "AUX"
            )
            && !((name.starts_with("COM") || name.starts_with("LPT"))
                && name.chars().count() == 4
                && name.ends_with(|c: char| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³')))
    })
}

fn local_file(raw: &str) -> Option<File> {
    if !disk_path(raw) {
        return None;
    }
    let root = [u16::from(raw.as_bytes()[0]), 58, 92, 0];
    // SAFETY: NUL-terminated drive root. Fixed, removable and RAM disks only.
    if !matches!(unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) }, 2 | 3 | 6) {
        return None;
    }
    let path = Path::new(raw);
    let mut current = path.ancestors().collect::<Vec<_>>();
    if current.len() > 64 {
        return None;
    }
    while let Some(part) = current.pop() {
        let meta = std::fs::symlink_metadata(part).ok()?;
        if meta.file_attributes() & SKIP != 0 || (part == path && !meta.is_file()) {
            return None;
        }
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    (meta.is_file() && meta.file_attributes() & SKIP == 0).then_some(file)
}

/// Do not treat arbitrary binary content as a text document.
fn text_prefix(data: &[u8], more: bool) -> Option<String> {
    let text = if data.starts_with(&[255, 254]) || data.starts_with(&[254, 255]) {
        let le = data[0] == 255;
        let mut units: Vec<_> = data[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                if le {
                    u16::from_le_bytes([pair[0], pair[1]])
                } else {
                    u16::from_be_bytes([pair[0], pair[1]])
                }
            })
            .collect();
        if more && units.last().is_some_and(|u| (0xd800..=0xdbff).contains(u)) {
            units.pop();
        }
        String::from_utf16(&units).ok()?
    } else {
        let data = data.strip_prefix(&[239, 187, 191]).unwrap_or(data);
        match std::str::from_utf8(data) {
            Ok(s) => s.to_owned(),
            Err(e) if more && e.error_len().is_none() => {
                std::str::from_utf8(&data[..e.valid_up_to()])
                    .ok()?
                    .to_owned()
            }
            Err(_) => return None,
        }
    };
    (!text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')))
    .then_some(text)
}

fn read_body(file: File, ext: &str, len: u64) -> Option<Body> {
    let mut data = Vec::new();
    match ext {
        "txt" | "md" | "csv" | "log" | "toml" | "json" | "ini" | "yaml" | "yml" | "rs" | "html"
        | "css" | "xml" => {
            file.take(TEXT_LIMIT).read_to_end(&mut data).ok()?;
            text_prefix(&data, len > TEXT_LIMIT).map(Body::Text)
        }
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" if len <= PICTURE_LIMIT => {
            file.take(PICTURE_LIMIT + 1).read_to_end(&mut data).ok()?;
            if data.len() as u64 != len {
                return None;
            }
            decode(&data).map(Body::Picture)
        }
        _ => None,
    }
}

#[must_use]
pub fn load(raw: &str) -> Option<Preview> {
    let file = local_file(raw)?;
    let bytes = file.metadata().ok()?.len();
    let ext = Path::new(raw)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    Some(Preview {
        bytes,
        body: read_body(file, &ext, bytes).unwrap_or(Body::Metadata),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_devices_alternate_streams_and_unc_without_opening_them() {
        for raw in [
            r"\\server\share\a.txt",
            r"\\?\C:\tmp\file.txt",
            r"\\.\pipe\test",
            r"C:relative.txt",
            "shell:Recent",
            "https://example.test",
            r"C:\dir\..\file.txt",
            r"C:\CON.txt",
            r"C:\file.txt:hidden",
            r"C:\com1",
            r"C:\LPT².log",
            "a",
            "я:",
        ] {
            assert!(!disk_path(raw), "{raw}");
        }
        assert!(disk_path(r"E:\Планы\Июль 2026.txt"));
        assert!(disk_path("C:/temp/contents.pdf"));
    }
    #[test]
    fn utf8_and_utf16_prefixes_do_not_split_code_points() {
        assert_eq!(
            text_prefix(&[0xef, 0xbb, 0xbf, b'x', 0xd0], true).as_deref(),
            Some("x")
        );
        assert!(text_prefix(&[b'x', 0xd0], false).is_none());
        assert_eq!(
            text_prefix(&[255, 254, 0x2f, 4, 0x3d, 0xd8], true).as_deref(),
            Some("Я")
        );
        assert_eq!(
            text_prefix(&[254, 255, 4, 0x2f], false).as_deref(),
            Some("Я")
        );
        assert!(text_prefix(b"bad\0text", false).is_none());
    }
    #[test]
    fn unsupported_extensions_only_get_metadata() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(read_body(File::open(&path).unwrap(), "lnk", 0).is_none());
        assert!(read_body(File::open(&path).unwrap(), "png", PICTURE_LIMIT + 1).is_none());
        assert!(
            matches!(read_body(File::open(path).unwrap(), "toml", 100), Some(Body::Text(s)) if s.starts_with("[package]"))
        );
    }
}
