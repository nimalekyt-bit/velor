use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFolderConfig {
    pub label: String,
    pub folder: PathBuf,
}
