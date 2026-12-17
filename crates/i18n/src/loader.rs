use std::collections::HashMap;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LocaleError {
    #[error("failed to read locale file: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse Fluent resource")]
    FluentParse,
}

#[derive(Debug, Clone)]
pub struct LocaleCatalog {
    sources: HashMap<String, String>,
}

impl LocaleCatalog {
    #[must_use]
    pub fn with_builtins() -> Self {
        let mut sources = HashMap::new();
        sources.insert(
            "ru".to_owned(),
            include_str!("../../../assets/locales/ru.ftl").to_owned(),
        );
        sources.insert(
            "en".to_owned(),
            include_str!("../../../assets/locales/en.ftl").to_owned(),
        );
        Self { sources }
    }

    pub fn load_user_dir(&mut self, dir: &Path) -> Result<(), LocaleError> {
        if !dir.exists() {
            return Ok(());
        }
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("ftl")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                let content = std::fs::read_to_string(&path)?;
                self.sources.insert(stem.to_lowercase(), content);
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn available_locales(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.sources.keys().cloned().collect();
        keys.sort();
        keys
    }

    #[must_use]
    pub fn get_source(&self, tag: &str) -> Option<&str> {
        self.sources.get(&tag.to_lowercase()).map(String::as_str)
    }
}
