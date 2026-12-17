use fluent_bundle::FluentArgs;
use std::path::Path;
use std::sync::RwLock;

use crate::fallback::format_with_fallback;
use crate::loader::LocaleCatalog;
use crate::locale_detect::detect_system_locale;
use crate::pseudo::pseudolocalize;

pub struct I18nService {
    inner: RwLock<I18nState>,
}

struct I18nState {
    catalog: LocaleCatalog,
    active_locale: String,
    pseudo_mode: bool,
}

impl I18nService {
    #[must_use]
    pub fn new(requested_locale: &str, user_locales_dir: Option<&Path>) -> Self {
        let mut catalog = LocaleCatalog::with_builtins();
        if let Some(dir) = user_locales_dir {
            let _ = catalog.load_user_dir(dir);
        }
        let (active_locale, pseudo_mode) = resolve_locale_setting(requested_locale);
        Self {
            inner: RwLock::new(I18nState {
                catalog,
                active_locale,
                pseudo_mode,
            }),
        }
    }

    pub fn set_locale(&self, requested_locale: &str) {
        if let Ok(mut guard) = self.inner.write() {
            let (active_locale, pseudo_mode) = resolve_locale_setting(requested_locale);
            guard.active_locale = active_locale;
            guard.pseudo_mode = pseudo_mode;
        }
    }

    pub fn reload_user_dir(&self, dir: &Path) {
        if let Ok(mut guard) = self.inner.write() {
            let _ = guard.catalog.load_user_dir(dir);
        }
    }

    #[must_use]
    pub fn text(&self, key: &str) -> String {
        self.text_with_args(key, None)
    }

    #[must_use]
    pub fn text_with_args(&self, key: &str, args: Option<&FluentArgs<'_>>) -> String {
        let Ok(guard) = self.inner.read() else {
            return key.to_owned();
        };
        let rendered = format_with_fallback(&guard.catalog, &guard.active_locale, key, args);
        if guard.pseudo_mode {
            pseudolocalize(&rendered)
        } else {
            rendered
        }
    }

    #[must_use]
    pub fn active_locale(&self) -> String {
        self.inner
            .read()
            .map(|g| g.active_locale.clone())
            .unwrap_or_else(|_| "en".to_owned())
    }
}

fn resolve_locale_setting(requested: &str) -> (String, bool) {
    let trimmed = requested.trim();
    if trimmed.eq_ignore_ascii_case("pseudo") {
        ("en".to_owned(), true)
    } else if trimmed.eq_ignore_ascii_case("auto") || trimmed.is_empty() {
        (detect_system_locale(), false)
    } else {
        (trimmed.to_owned(), false)
    }
}
