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

fn collect_relative_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_relative_files(root, &path, out)?;
        } else if meta.is_file()
            && let Ok(rel) = path.strip_prefix(root)
            && !crate::extract::is_protected_path(rel)
        {
            out.push(rel.to_path_buf());
        }
    }
    Ok(())
}

/// Atomically replaces every file in `target_dir` from `staged_dir` with `.prev` backups.
/// User state (`data/`, `portable.flag`, `isolated.flag`, `config.toml`, `*.log`) is preserved.
/// If any file fails to swap, every previously swapped file is rolled back.
pub fn apply_directory_swap(target_dir: &Path, staged_dir: &Path) -> std::io::Result<usize> {
    let mut files = Vec::new();
    collect_relative_files(staged_dir, staged_dir, &mut files)?;
    let mut applied: Vec<(PathBuf, bool)> = Vec::with_capacity(files.len());
    for rel in &files {
        let dst = target_dir.join(rel);
        let src = staged_dir.join(rel);
        let existed = dst.exists();
        if let Some(parent) = dst.parent()
            && let Err(err) = std::fs::create_dir_all(parent)
        {
            rollback_applied(target_dir, &applied);
            return Err(err);
        }
        if let Err(err) = atomic_swap_with_backup(&dst, &src) {
            rollback_applied(target_dir, &applied);
            return Err(err);
        }
        applied.push((rel.clone(), existed));
    }
    Ok(applied.len())
}

fn rollback_applied(target_dir: &Path, applied: &[(PathBuf, bool)]) {
    for (rel, existed) in applied.iter().rev() {
        let dst = target_dir.join(rel);
        if *existed {
            let _ = rollback_from_backup(&dst);
        } else {
            let _ = std::fs::remove_file(&dst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_swap_updates_files_and_preserves_user_state() {
        let root = std::env::temp_dir().join(format!("velor_dir_swap_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let target = root.join("target");
        let staged = root.join("staged");
        std::fs::create_dir_all(target.join("data")).unwrap();
        std::fs::create_dir_all(staged.join("assets")).unwrap();
        std::fs::write(target.join("velor.exe"), b"old").unwrap();
        std::fs::write(target.join("portable.flag"), b"").unwrap();
        std::fs::write(target.join("data/config.toml"), b"user").unwrap();
        std::fs::write(staged.join("velor.exe"), b"new").unwrap();
        std::fs::write(staged.join("assets/a.txt"), b"asset").unwrap();
        std::fs::write(staged.join("config.toml"), b"bad").unwrap();

        assert_eq!(apply_directory_swap(&target, &staged).unwrap(), 2);
        assert_eq!(std::fs::read(target.join("velor.exe")).unwrap(), b"new");
        assert_eq!(
            std::fs::read(target.join("velor.exe.prev")).unwrap(),
            b"old"
        );
        assert_eq!(
            std::fs::read(target.join("assets/a.txt")).unwrap(),
            b"asset"
        );
        assert!(target.join("portable.flag").exists());
        assert_eq!(
            std::fs::read(target.join("data/config.toml")).unwrap(),
            b"user"
        );
        assert!(!target.join("config.toml").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
