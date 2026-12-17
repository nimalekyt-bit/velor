use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PackageError {
    #[error("failed to open .velortheme package: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid archive format: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("manifest.toml missing inside .velortheme")]
    MissingManifest,
    #[error("invalid manifest TOML: {0}")]
    ManifestToml(#[from] toml::de::Error),
    #[error("theme requires newer Velor engine version {required}, current is {current}")]
    IncompatibleEngine { required: String, current: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePackageManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub min_engine_version: String,
    pub theme_file: String,
    pub shader_file: Option<String>,
}

impl ThemePackageManifest {
    pub fn inspect_archive(path: &Path, engine_version: &str) -> Result<Self, PackageError> {
        let file = std::fs::File::open(path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let mut entry = archive
            .by_name("manifest.toml")
            .map_err(|_| PackageError::MissingManifest)?;
        let mut raw = String::new();
        entry.read_to_string(&mut raw)?;
        let manifest: Self = toml::from_str(&raw)?;
        if manifest.min_engine_version.as_str() > engine_version {
            return Err(PackageError::IncompatibleEngine {
                required: manifest.min_engine_version,
                current: engine_version.to_owned(),
            });
        }
        Ok(manifest)
    }
}
