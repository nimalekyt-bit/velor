use std::io::Write;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::migration::migrate_toml_string;
use crate::schema::VelorConfig;

const MAX_BACKUPS: usize = 3;

#[derive(Debug, Error)]
pub enum AtomicIoError {
    #[error("invalid settings update")]
    InvalidUpdate,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML serialize error: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("TOML parse error: {0}")]
    Parse(#[from] toml::de::Error),
}

#[must_use]
pub fn backup_path(path: &Path, index: usize) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.toml");
    path.with_file_name(format!("{name}.bak.{index}"))
}

// Keep the lock on a separate file: renaming the config replaces its file identity.
// Both the core and the settings process use this lock for the entire write transaction.
fn lock_writer(path: &Path) -> std::io::Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("toml.lock"))?;
    lock.lock()?;
    Ok(lock)
}

pub fn save_config_atomic(path: &Path, cfg: &VelorConfig) -> Result<(), AtomicIoError> {
    let _lock = lock_writer(path)?;
    write_locked(path, cfg)
}

/// Edit only the requested fields of the latest committed config under the same
/// writer lock as the core. Never overwrite an unreadable config with defaults.
pub fn update_config_atomic(
    path: &Path,
    edit: impl FnOnce(VelorConfig) -> Option<VelorConfig>,
) -> Result<VelorConfig, AtomicIoError> {
    let _lock = lock_writer(path)?;
    let current = migrate_toml_string(&std::fs::read_to_string(path)?)?;
    let next = edit(current).ok_or(AtomicIoError::InvalidUpdate)?;
    write_locked(path, &next)?;
    Ok(next)
}

/// Preserve concurrent edits from the settings process. Compare the dock's
/// local copy to its last loaded snapshot, not to the newer file on disk.
pub fn commit_config_changes(
    path: &Path,
    baseline: &VelorConfig,
    edited: &VelorConfig,
) -> Result<VelorConfig, AtomicIoError> {
    let _lock = lock_writer(path)?;
    let latest = migrate_toml_string(&std::fs::read_to_string(path)?)?;
    let mut merged = toml::Table::try_from(&latest)?;
    apply_delta(
        &mut merged,
        &toml::Table::try_from(baseline)?,
        &toml::Table::try_from(edited)?,
    );
    let next: VelorConfig = merged.try_into()?;
    if next != latest {
        write_locked(path, &next)?;
    }
    Ok(next)
}

fn apply_delta(latest: &mut toml::Table, before: &toml::Table, after: &toml::Table) {
    for key in before.keys() {
        if !after.contains_key(key) {
            latest.remove(key);
        }
    }
    for (key, value) in after {
        let old = before.get(key);
        if old == Some(value) {
            continue;
        }
        if let (
            Some(toml::Value::Table(target)),
            Some(toml::Value::Table(a)),
            toml::Value::Table(b),
        ) = (latest.get_mut(key), old, value)
        {
            apply_delta(target, a, b);
        } else {
            latest.insert(key.clone(), value.clone());
        }
    }
}

fn write_locked(path: &Path, cfg: &VelorConfig) -> Result<(), AtomicIoError> {
    let encoded = toml::to_string_pretty(cfg)?;
    let tmp = path.with_extension("toml.tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(encoded.as_bytes())?;
    file.sync_all()?;
    drop(file);
    if path.try_exists()? {
        rotate_backups(path)?;
    }
    // rename replaces an existing file in place on Windows as well. Removing
    // the old file first would expose a missing config to readers on failure.
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn read_config(path: &Path) -> Result<Option<VelorConfig>, AtomicIoError> {
    match std::fs::read_to_string(path) {
        Ok(raw) => Ok(migrate_toml_string(&raw).ok()),
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

pub fn load_config_with_recovery(path: &Path) -> Result<VelorConfig, AtomicIoError> {
    if let Some(cfg) = read_config(path)? {
        return Ok(cfg);
    }
    let _lock = lock_writer(path)?;
    if let Some(cfg) = read_config(path)? {
        return Ok(cfg);
    }
    for idx in 1..=MAX_BACKUPS {
        let bak = backup_path(path, idx);
        if let Some(cfg) = read_config(&bak)? {
            tracing::warn!(backup = %bak.display(), "recovered config from backup");
            write_locked(path, &cfg)?;
            return Ok(cfg);
        }
    }

    let default_cfg = VelorConfig::default();
    write_locked(path, &default_cfg)?;
    Ok(default_cfg)
}

fn rotate_backups(path: &Path) -> std::io::Result<()> {
    let oldest = backup_path(path, MAX_BACKUPS);
    if oldest.exists() {
        std::fs::remove_file(&oldest)?;
    }
    for idx in (1..MAX_BACKUPS).rev() {
        let src = backup_path(path, idx);
        if src.exists() {
            std::fs::rename(&src, backup_path(path, idx + 1))?;
        }
    }
    std::fs::copy(path, backup_path(path, 1))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_dock_only_commits_its_own_changes() {
        let path = std::env::temp_dir()
            .join(format!("velor-delta-{}", std::process::id()))
            .join("config.toml");
        let initial = VelorConfig {
            custom_launcher_cmd: Some("launcher".into()),
            ..Default::default()
        };
        save_config_atomic(&path, &initial).unwrap();
        update_config_atomic(&path, |mut settings| {
            settings.screenshot_friendly = false;
            settings.display.multi_monitor_docks = true;
            settings.dock_opacity = 0.45;
            Some(settings)
        })
        .unwrap();
        let mut dock = initial.clone();
        dock.pinned_apps.push("another.exe".into());
        dock.custom_launcher_cmd = None;
        dock.display.oled_idle_dim = 0.55;
        let saved = commit_config_changes(&path, &initial, &dock).unwrap();
        assert!(!saved.screenshot_friendly);
        assert!(saved.display.multi_monitor_docks);
        assert_eq!(saved.display.oled_idle_dim, 0.55);
        assert_eq!(saved.custom_launcher_cmd, None);
        assert_eq!(saved.pinned_apps, dock.pinned_apps);
        assert_eq!(saved.dock_opacity, 0.45);
        assert_eq!(saved, load_config_with_recovery(&path).unwrap());
        update_config_atomic(&path, |mut settings| {
            settings.screenshot_friendly = true;
            Some(settings)
        })
        .unwrap();
        let mut change = saved.clone();
        change.active_theme = "rose_quartz".into();
        assert!(
            commit_config_changes(&path, &saved, &change)
                .unwrap()
                .screenshot_friendly
        );
        std::fs::write(&path, "invalid = [").unwrap();
        assert!(commit_config_changes(&path, &saved, &change).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "invalid = [");
        for i in 1..=MAX_BACKUPS {
            let _ = std::fs::remove_file(backup_path(&path, i));
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(path.with_extension("toml.lock")).unwrap();
        std::fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn legacy_config_keeps_alt_space_and_round_trips_alternatives() {
        use core_types::SpotlightShortcut;
        let encoded = toml::to_string(&VelorConfig::default()).unwrap();
        let old = encoded
            .lines()
            .filter(|l| !l.starts_with("spotlight_shortcut"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut cfg = migrate_toml_string(&old).unwrap();
        assert_eq!(cfg.spotlight_shortcut, SpotlightShortcut::AltSpace);
        for choice in [SpotlightShortcut::CtrlAltSpace, SpotlightShortcut::Disabled] {
            cfg.spotlight_shortcut = choice;
            assert_eq!(
                migrate_toml_string(&toml::to_string(&cfg).unwrap()).unwrap(),
                cfg
            );
        }
    }

    #[test]
    fn failed_update_leaves_last_file_intact() {
        let dir = std::env::temp_dir().join(format!("velor-save-{}", std::process::id()));
        let path = dir.join("config.toml");
        let cfg = VelorConfig {
            pinned_apps: vec!["test.exe".into()],
            ..Default::default()
        };
        save_config_atomic(&path, &cfg).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(update_config_atomic(&path, |_| None).is_err());
        assert_eq!(before, std::fs::read(&path).unwrap());
        let tmp = path.with_extension("toml.tmp");
        std::fs::create_dir(&tmp).unwrap();
        assert!(save_config_atomic(&path, &VelorConfig::default()).is_err());
        assert_eq!(before, std::fs::read(&path).unwrap());
        std::fs::remove_dir(&tmp).unwrap();
        let updated = update_config_atomic(&path, |mut latest| {
            latest.dock_opacity = 0.6;
            Some(latest)
        })
        .unwrap();
        assert_eq!(updated.pinned_apps, cfg.pinned_apps);
        assert_eq!(updated, load_config_with_recovery(&path).unwrap());
        std::fs::remove_file(backup_path(&path, 1)).unwrap();
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(path.with_extension("toml.lock")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
