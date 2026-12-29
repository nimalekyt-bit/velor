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

const BUILTINS: [(&str, &str); 2] = [
    ("ru", include_str!("../../../assets/locales/ru.ftl")),
    ("en", include_str!("../../../assets/locales/en.ftl")),
];

pub(crate) fn builtin(tag: &str) -> Option<&'static str> {
    BUILTINS
        .iter()
        .find_map(|&(key, source)| (key == tag).then_some(source))
}

#[derive(Debug, Clone)]
pub struct LocaleCatalog {
    sources: HashMap<String, String>,
}

impl LocaleCatalog {
    #[must_use]
    pub fn with_builtins() -> Self {
        let sources = BUILTINS
            .iter()
            .map(|&(tag, ftl)| (tag.to_owned(), ftl.to_owned()))
            .collect();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{I18nService, fallback::format_with_fallback};

    #[test]
    fn live_pill_and_wheel_captions_resolve_in_the_built_binary() {
        for (lang, focus, minutes, on, wheel) in [
            ("ru", "Фокус", "мин", "Вкл.", "Колесо мыши"),
            ("en", "Focus", "min", "On", "Mouse wheel"),
        ] {
            let loc = I18nService::new(lang, None);
            for (key, text) in [
                ("island-focus", focus),
                ("island-min", minutes),
                ("island-on", on),
                ("settings-wheel", wheel),
            ] {
                assert_eq!(loc.text(key), text, "{lang} {key}");
            }
            for key in [
                "island-off",
                "island-muted",
                "island-download",
                "island-recording",
                "island-timer",
                "island-finished",
                "island-break",
                "settings-wheel-bar",
                "settings-wheel-pill",
                "settings-wheel-volume",
                "settings-wheel-desktops",
                "settings-wheel-track",
                "settings-wheel-off",
            ] {
                assert_ne!(loc.text(key), key, "{lang} {key}");
            }
        }
    }

    #[test]
    fn stage_two_labels_are_present_in_both_builtins_without_english_fallback() {
        for (tag, output, find, preview) in [
            ("ru", "Выход", "Поиск в буфере", "Быстрый просмотр"),
            ("en", "Output", "Search clipboard", "Quick Look"),
        ] {
            let loc = I18nService::new(tag, None);
            assert_eq!(loc.text("cc-output"), output);
            assert_eq!(loc.text("clip-search"), find);
            assert_eq!(loc.text("spot-preview"), preview);
            let catalog = LocaleCatalog::with_builtins();
            let bundled = catalog.get_source(tag).unwrap();
            for source in ["ru", "en"].map(|lang| builtin(lang).unwrap()) {
                for (key, _) in source.lines().filter_map(|line| line.split_once(" = ")) {
                    if [
                        "cc-",
                        "spot-",
                        "clip-",
                        "settings-clipboard",
                        "settings-sources",
                    ]
                    .iter()
                    .any(|prefix| key.starts_with(prefix))
                    {
                        let expected = bundled
                            .lines()
                            .filter_map(|line| line.split_once(" = "))
                            .find_map(|(k, value)| (k == key).then_some(value))
                            .unwrap_or_else(|| panic!("missing {tag} {key}"));
                        assert!(!expected.is_empty());
                        assert_eq!(loc.text(key), expected, "{tag} {key}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_partial_older_translation_preserves_local_overrides_and_new_captions() {
        let mut catalog = LocaleCatalog::with_builtins();
        catalog
            .sources
            .insert("ru".into(), "top-desktop = Локальный перевод".into());
        assert_eq!(
            format_with_fallback(&catalog, "ru", "top-desktop", None),
            "Локальный перевод"
        );
        assert_eq!(
            format_with_fallback(&catalog, "ru", "island-focus", None),
            "Фокус"
        );
    }
}
