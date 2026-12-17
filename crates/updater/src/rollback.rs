use std::path::{Path, PathBuf};

#[must_use]
pub fn backup_binary_path(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("velor.exe");
    target.with_file_name(format!("{name}.prev"))
}

pub fn atomic_swap_with_backup(current: &Path, staged_new: &Path) -> std::io::Result<()> {
    let backup = backup_binary_path(current);
    if backup.exists() {
        std::fs::remove_file(&backup)?;
    }
    if current.exists() {
        std::fs::rename(current, &backup)?;
    }
    if let Err(err) = std::fs::copy(staged_new, current) {
        if backup.exists() {
            let _ = std::fs::rename(&backup, current);
        }
        return Err(err);
    }
    Ok(())
}

pub fn rollback_from_backup(current: &Path) -> std::io::Result<bool> {
    let backup = backup_binary_path(current);
    if !backup.exists() {
        return Ok(false);
    }
    if current.exists() {
        std::fs::remove_file(current)?;
    }
    std::fs::rename(&backup, current)?;
    Ok(true)
}
