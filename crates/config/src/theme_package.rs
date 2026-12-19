use crate::ThemeConfig;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;
use thiserror::Error;
use zip::write::SimpleFileOptions;

#[derive(Debug, Error)]
pub enum PackageError {
    #[error("failed to open .velortheme package: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid archive format: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("manifest.toml missing inside .velortheme")]
    MissingManifest,
    #[error("theme file {0} missing inside .velortheme")]
    MissingThemeFile(String),
    #[error("invalid manifest TOML: {0}")]
    ManifestToml(#[from] toml::de::Error),
    #[error("failed to serialize theme TOML: {0}")]
    SerializeToml(#[from] toml::ser::Error),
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

#[must_use]
pub fn sanitize_theme_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "custom_theme".to_owned()
    } else {
        cleaned
    }
}

pub fn export_theme_package(theme: &ThemeConfig, out_path: &Path) -> Result<(), PackageError> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let manifest = ThemePackageManifest {
        schema_version: 1,
        id: sanitize_theme_id(&theme.id),
        name: theme.name.clone(),
        author: "Velor User".to_owned(),
        version: "1.0.0".to_owned(),
        min_engine_version: "0.1.0".to_owned(),
        theme_file: "theme.toml".to_owned(),
        shader_file: theme.custom_shader_path.clone(),
    };
    let manifest_toml = toml::to_string_pretty(&manifest)?;
    let theme_toml = toml::to_string_pretty(theme)?;

    let file = std::fs::File::create(out_path)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("manifest.toml", opts)?;
    zip.write_all(manifest_toml.as_bytes())?;
    zip.start_file("theme.toml", opts)?;
    zip.write_all(theme_toml.as_bytes())?;
    zip.finish()?;
    Ok(())
}

pub fn import_theme_package(
    archive_path: &Path,
    themes_dir: &Path,
    engine_version: &str,
) -> Result<ThemeConfig, PackageError> {
    let manifest = ThemePackageManifest::inspect_archive(archive_path, engine_version)?;
    let file = std::fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut entry = archive
        .by_name(&manifest.theme_file)
        .map_err(|_| PackageError::MissingThemeFile(manifest.theme_file.clone()))?;
    let mut raw = String::new();
    entry.read_to_string(&mut raw)?;
    let mut theme: ThemeConfig = toml::from_str(&raw)?;
    theme.id = sanitize_theme_id(&theme.id);
    std::fs::create_dir_all(themes_dir)?;
    let dest = themes_dir.join(format!("{}.toml", theme.id));
    let out_toml = toml::to_string_pretty(&theme)?;
    std::fs::write(dest, out_toml)?;
    Ok(theme)
}

#[must_use]
pub fn load_theme_by_id(id: &str, themes_dir: &Path) -> Option<ThemeConfig> {
    if let Ok(t) = ThemeConfig::builtin(id) {
        return Some(t);
    }
    let safe_id = sanitize_theme_id(id);
    let candidate = themes_dir.join(format!("{safe_id}.toml"));
    ThemeConfig::load_from_path(&candidate).ok()
}

#[must_use]
pub fn list_custom_theme_ids(themes_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(themes_dir) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
            && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
        {
            ids.push(stem.to_owned());
        }
    }
    ids.sort();
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velortheme_export_import_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("velor_theme_pkg_{}", std::process::id()));
        let pkg = tmp.join("sunset.velortheme");
        let themes_dir = tmp.join("themes");
        let mut theme = ThemeConfig::builtin("sunset_amber").expect("builtin");
        theme.id = "my_custom_sunset".to_owned();
        theme.name = "My Custom Sunset".to_owned();

        export_theme_package(&theme, &pkg).expect("export ok");
        let imported = import_theme_package(&pkg, &themes_dir, "0.1.0").expect("import ok");
        assert_eq!(imported.id, "my_custom_sunset");
        assert_eq!(imported.name, "My Custom Sunset");
        let loaded = load_theme_by_id("my_custom_sunset", &themes_dir).expect("load ok");
        assert_eq!(loaded, imported);
        assert!(list_custom_theme_ids(&themes_dir).contains(&"my_custom_sunset".to_owned()));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
