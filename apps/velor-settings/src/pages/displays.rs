use config::DisplaySettings;

#[must_use]
pub fn is_oled_protection_enabled(settings: &DisplaySettings) -> bool {
    settings.oled_care_enabled
}
