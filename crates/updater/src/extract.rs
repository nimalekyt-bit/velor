//! Safe ZIP extraction for in-app updates (path traversal protection, user-data exclusion).
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use zip::ZipArchive;

/// Returns true when `rel` belongs to user/instance state that must never be overwritten.
pub fn is_protected_path(rel: &Path) -> bool {
    let mut comps = rel.components();
    let Some(Component::Normal(first)) = comps.next() else {
        return true;
    };
    let top = first.to_string_lossy().to_ascii_lowercase();
    if matches!(
        top.as_str(),
        "data" | "portable.flag" | "isolated.flag" | "config.toml"
    ) {
        return true;
    }
    let ext = rel
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    matches!(ext.as_deref(), Some("log" | "prev"))
}

fn sanitize_relative(raw: &str) -> Result<PathBuf, String> {
    let normalized = raw.replace('\\', "/");
    let path = Path::new(&normalized);
    if path.is_absolute() {
        return Err(format!("absolute path in archive: {raw}"));
    }
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("unsafe path in archive: {raw}"));
            }
        }
    }
    Ok(clean)
}

fn common_top_dir(paths: &[PathBuf]) -> Option<std::ffi::OsString> {
    let mut root: Option<std::ffi::OsString> = None;
    for p in paths {
        let mut comps = p.components();
        let Some(Component::Normal(first)) = comps.next() else {
            return None;
        };
        comps.next()?;
        match &root {
            None => root = Some(first.to_os_string()),
            Some(prev) if prev == first => {}
            Some(_) => return None,
        }
    }
    root
}

/// Extracts a release ZIP into `dest_dir`, stripping a single wrapper folder if present
/// and skipping protected user-data files (`data/`, `portable.flag`, `isolated.flag`, `*.log`).
pub fn extract_release_zip(zip_path: &Path, dest_dir: &Path) -> Result<usize, String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut entry_paths = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let clean = sanitize_relative(entry.name())?;
        if !clean.as_os_str().is_empty() {
            entry_paths.push(clean);
        }
    }
    let strip = common_top_dir(&entry_paths);
    if dest_dir.exists() {
        let _ = fs::remove_dir_all(dest_dir);
    }
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;

    let mut extracted = 0_usize;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let raw_rel = sanitize_relative(entry.name())?;
        if raw_rel.as_os_str().is_empty() {
            continue;
        }
        let rel = match &strip {
            Some(prefix) => raw_rel
                .strip_prefix(prefix)
                .unwrap_or(&raw_rel)
                .to_path_buf(),
            None => raw_rel,
        };
        if rel.as_os_str().is_empty() || is_protected_path(&rel) {
            continue;
        }
        let out_path = dest_dir.join(&rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
        io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
        extracted += 1;
    }
    if extracted == 0 {
        return Err("empty update archive".to_owned());
    }
    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn extracts_release_safely_and_skips_user_state() {
        let root = std::env::temp_dir().join(format!("velor_zip_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("rel.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            let opts = SimpleFileOptions::default();
            for (name, body) in [
                ("velor.exe", b"exe".as_slice()),
                ("assets/locales/ru.ftl", b"hi = ok".as_slice()),
                ("portable.flag", b""),
                ("isolated.flag", b""),
                ("data/config.toml", b"secret"),
            ] {
                z.start_file(name, opts).unwrap();
                z.write_all(body).unwrap();
            }
            z.finish().unwrap();
        }
        let out = root.join("staged");
        assert_eq!(extract_release_zip(&zip_path, &out).unwrap(), 2);
        assert!(out.join("velor.exe").exists());
        assert!(out.join("assets/locales/ru.ftl").exists());
        assert!(!out.join("portable.flag").exists());
        assert!(!out.join("isolated.flag").exists());
        assert!(!out.join("data/config.toml").exists());

        let bad_zip = root.join("bad.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&bad_zip).unwrap());
            z.start_file("../evil.exe", SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"no").unwrap();
            z.finish().unwrap();
        }
        assert!(extract_release_zip(&bad_zip, &root.join("bad_out")).is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
