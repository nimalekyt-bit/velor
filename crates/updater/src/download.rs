use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedUpdate {
    pub version: String,
    pub staging_dir: PathBuf,
    pub verified: bool,
}

impl StagedUpdate {
    #[must_use]
    pub fn target_file(&self, relative_path: &str) -> PathBuf {
        self.staging_dir.join(relative_path)
    }

    #[must_use]
    pub fn is_ready(&self, required_bin: &Path) -> bool {
        self.verified && self.staging_dir.join(required_bin).exists()
    }
}
