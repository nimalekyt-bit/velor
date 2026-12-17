use config::ThemeConfig;

#[must_use]
pub fn available_themes() -> Vec<&'static str> {
    ThemeConfig::builtin_ids().to_vec()
}
