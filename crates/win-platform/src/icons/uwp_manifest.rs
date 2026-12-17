use std::path::{Path, PathBuf};

#[must_use]
pub fn find_uwp_manifest(package_root: &Path) -> Option<PathBuf> {
    let candidate = package_root.join("AppxManifest.xml");
    candidate.exists().then_some(candidate)
}
