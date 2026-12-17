use std::io::Write;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::migration::migrate_toml_string;
use crate::schema::VelorConfig;

const MAX_BACKUPS: usize = 3;

#[derive(Debug, Error)]
pub enum AtomicIoError {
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

pub fn save_config_atomic(path: &Path, cfg: &VelorConfig) -> Result<(), AtomicIoError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    if path.exists() {
        rotate_backups(path)?;
    }

    let encoded = toml::to_string_pretty(cfg)?;
    let tmp = path.with_extension("toml.tmp");
    {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(encoded.as_bytes())?;
        file.sync_all()?;
    }

    if path.exists() {
        std::fs::remove_file(path)?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load_config_with_recovery(path: &Path) -> Result<VelorConfig, AtomicIoError> {
    if let Ok(raw) = std::fs::read_to_string(path)
        && let Ok(cfg) = migrate_toml_string(&raw)
    {
        return Ok(cfg);
    }

    for idx in 1..=MAX_BACKUPS {
        let bak = backup_path(path, idx);
        if let Ok(raw) = std::fs::read_to_string(&bak)
            && let Ok(cfg) = migrate_toml_string(&raw)
        {
            tracing::warn!(backup = %bak.display(), "recovered config from backup");
            let _ = save_config_atomic(path, &cfg);
            return Ok(cfg);
        }
    }

    let default_cfg = VelorConfig::default();
    save_config_atomic(path, &default_cfg)?;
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
