use super::*;

#[test]
fn upgrade_keeps_old_dock_settings_and_roundtrips_new_styles() {
    let mut table: toml::Table =
        toml::from_str(&toml::to_string(&VelorConfig::default()).unwrap()).unwrap();
    table.remove("spectrum_style");
    table.remove("spectrum_strength");
    let mut cfg: VelorConfig = toml::from_str(&toml::to_string(&table).unwrap()).unwrap();
    assert_eq!(cfg.spectrum_style, SpectrumStyle::Crystal);
    assert_eq!(cfg.spectrum_strength, 1.0);
    cfg.spectrum_style = SpectrumStyle::Wings;
    cfg.spectrum_strength = 0.65;
    let saved = toml::to_string(&cfg).unwrap();
    let loaded: VelorConfig = toml::from_str(&saved).unwrap();
    assert_eq!(cfg, loaded);
}
