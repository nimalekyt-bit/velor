use config::{ThemePackageManifest, theme_package::PackageError};
use std::path::Path;

pub fn inspect_theme_file(path: &Path) -> Result<ThemePackageManifest, PackageError> {
    ThemePackageManifest::inspect_archive(path, env!("CARGO_PKG_VERSION"))
}
