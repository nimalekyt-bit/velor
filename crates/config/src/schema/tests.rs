use super::*;
#[test]
fn shell_button_toggles_migrate_on_and_roundtrip_independently() {
    let mut value = toml::Value::try_from(VelorConfig::default()).unwrap();
    for key in [
        "snap_overlay_enabled",
        "desktop_pill_enabled",
        "notifications_button_enabled",
    ] {
        value.as_table_mut().unwrap().remove(key);
    }
    let mut cfg: VelorConfig = value.try_into().unwrap();
    assert!(
        cfg.snap_overlay_enabled && cfg.desktop_pill_enabled && cfg.notifications_button_enabled
    );
    cfg.snap_overlay_enabled = false;
    cfg.desktop_pill_enabled = false;
    cfg.notifications_button_enabled = false;
    assert_eq!(
        toml::from_str::<VelorConfig>(&toml::to_string(&cfg).unwrap()).unwrap(),
        cfg
    );
}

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

#[test]
fn profiles_without_wheel_actions_preserve_other_settings() {
    let expected = VelorConfig {
        top_bar_transparent: true,
        velor_alt_tab: true,
        ..Default::default()
    };
    let mut profile: toml::Table = toml::from_str(&toml::to_string(&expected).unwrap()).unwrap();
    profile.remove("top_bar_wheel");
    profile.remove("island_wheel");
    let migrated =
        crate::migration::migrate_toml_string(&toml::to_string(&profile).unwrap()).unwrap();
    assert_eq!(migrated.top_bar_wheel, BarWheel::Volume);
    assert_eq!(migrated.island_wheel, PillWheel::Track);
    assert_eq!(migrated, expected);
}

#[test]
fn wheel_actions_roundtrip_independently_with_the_settings_wire_names() {
    for (top_bar_wheel, bar) in [
        (BarWheel::Volume, "volume"),
        (BarWheel::Desktops, "desktops"),
        (BarWheel::Off, "off"),
    ] {
        for (island_wheel, pill) in [
            (PillWheel::Volume, "volume"),
            (PillWheel::Track, "track"),
            (PillWheel::Off, "off"),
        ] {
            let cfg = VelorConfig {
                top_bar_wheel,
                island_wheel,
                ..Default::default()
            };
            let raw = toml::to_string(&cfg).unwrap();
            let table: toml::Table = toml::from_str(&raw).unwrap();
            assert_eq!(table["top_bar_wheel"].as_str(), Some(bar));
            assert_eq!(table["island_wheel"].as_str(), Some(pill));
            assert_eq!(crate::migration::migrate_toml_string(&raw).unwrap(), cfg);
        }
    }
}

#[test]
fn upgrades_preserve_windows_clipboard_and_keep_external_events_off() {
    let mut table = toml::Table::try_from(VelorConfig::default()).unwrap();
    for key in ["clipboard_history", "island_sources"] {
        table.remove(key);
    }
    let mut cfg: VelorConfig = toml::Value::Table(table).try_into().unwrap();
    assert!(!cfg.clipboard_history && !cfg.island_sources);
    cfg.clipboard_history = true;
    cfg.island_sources = true;
    assert_eq!(
        toml::from_str::<VelorConfig>(&toml::to_string(&cfg).unwrap()).unwrap(),
        cfg
    );
}
