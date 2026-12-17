#[must_use]
pub fn detect_system_locale() -> String {
    for var in ["VELOR_LOCALE", "LC_ALL", "LANG"] {
        if let Ok(val) = std::env::var(var)
            && !val.trim().is_empty()
        {
            let clean = val.split('.').next().unwrap_or("en").replace('_', "-");
            return clean;
        }
    }
    "ru".to_owned()
}
