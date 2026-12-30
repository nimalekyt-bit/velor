use config::atomic_io::{load_config_with_recovery, update_config_atomic};
use config::{ThemeConfig, VelorConfig, VelorPaths};
use i18n::I18nService;
use ipc::{IpcCommand, RuntimeStatsSnapshot};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::Sender;
use win_platform::wallpaper::{
    WALLPAPER_PRESETS, apply_wallpaper_path, generate_and_apply_preset, pick_custom_wallpaper_file,
    query_current_wallpaper,
};

#[path = "i18n_keys.rs"]
mod i18n_keys;
use i18n_keys::I18N_KEYS;

#[derive(Serialize)]
struct ThemeDto {
    id: String,
    name: String,
    tint: [f32; 4],
    accent: [f32; 4],
}

#[derive(Serialize)]
struct WallpaperDto {
    id: String,
    label: String,
}

#[derive(Serialize)]
struct StatePayload {
    version: &'static str,
    config: VelorConfig,
    app_icons: Vec<Option<String>>,
    themes: Vec<ThemeDto>,
    wallpapers: Vec<WallpaperDto>,
    i18n: HashMap<String, String>,
    stats: Option<RuntimeStatsSnapshot>,
    initial_tab: String,
}

pub struct SettingsBackend {
    paths: VelorPaths,
    cfg: VelorConfig,
    app_icons: Vec<Option<String>>,
    pub stats: Option<RuntimeStatsSnapshot>,
    ipc: Sender<IpcCommand>,
    i18n: I18nService,
    initial_tab: String,
}

impl SettingsBackend {
    pub fn new(initial_tab: &str, ipc: Sender<IpcCommand>) -> Self {
        let paths = VelorPaths::discover();
        let cfg = load_config_with_recovery(&paths.config_file()).unwrap_or_default();
        let app_icons = Vec::new();
        let i18n = I18nService::new(&cfg.locale, Some(&paths.locales_dir));
        Self {
            paths,
            cfg,
            app_icons,
            stats: None,
            ipc,
            i18n,
            initial_tab: initial_tab.to_owned(),
        }
    }

    pub fn reload_if_changed(&mut self) -> Option<String> {
        let new = load_config_with_recovery(&self.paths.config_file()).ok()?;
        if self.cfg == new {
            return None;
        }
        self.cfg = new;
        self.i18n = I18nService::new(&self.cfg.locale, Some(&self.paths.locales_dir));
        Some(format!("window.__velorHydrate({})", self.state_json()))
    }
    pub fn pins(&self) -> Vec<String> {
        self.cfg.pinned_apps.iter().take(6).cloned().collect()
    }
    pub fn set_icons(&mut self, icons: Vec<Option<String>>) {
        self.app_icons = icons;
    }
    pub fn state_json(&self) -> String {
        let themes = ThemeConfig::builtin_ids()
            .iter()
            .filter_map(|id| {
                let t = ThemeConfig::builtin(id).ok()?;
                Some(ThemeDto {
                    id: (*id).to_owned(),
                    name: t.name,
                    tint: t.tint_color,
                    accent: t.accent_color,
                })
            })
            .collect();
        let wallpapers = WALLPAPER_PRESETS
            .iter()
            .map(|p| WallpaperDto {
                id: p.id.to_owned(),
                label: self.i18n.text(p.locale_key),
            })
            .collect();
        let mut dict = HashMap::with_capacity(I18N_KEYS.len());
        for &k in I18N_KEYS {
            dict.insert(k.to_owned(), self.i18n.text(k));
        }
        for p in WALLPAPER_PRESETS {
            dict.insert(p.locale_key.to_owned(), self.i18n.text(p.locale_key));
        }
        let payload = StatePayload {
            version: env!("CARGO_PKG_VERSION"),
            config: self.cfg.clone(),
            app_icons: self.app_icons.clone(),
            themes,
            wallpapers,
            i18n: dict,
            stats: self.stats.clone(),
            initial_tab: self.initial_tab.clone(),
        };
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned())
    }

    pub fn apply_action(&mut self, msg: &Value) -> Option<String> {
        let cmd = msg.get("cmd").and_then(Value::as_str)?;
        let file = self.paths.config_file();
        let result = match cmd {
            "save" => update_config_atomic(&file, |latest| merge_settings(latest, msg)),
            "reset_defaults" => update_config_atomic(&file, |latest| {
                Some(VelorConfig {
                    pinned_apps: latest.pinned_apps,
                    onboarding_completed: true,
                    pins_imported: true,
                    ..VelorConfig::default()
                })
            }),
            "apply_wallpaper" | "pick_wallpaper" | "restore_wallpaper" => {
                let previous = query_current_wallpaper();
                let applied = match cmd {
                    "apply_wallpaper" => {
                        let id = msg.get("id").and_then(Value::as_str)?;
                        let cache = self.paths.data_dir.join("wallpapers");
                        generate_and_apply_preset(id, &cache, 1920, 1080)
                            .map(|_| Some(id.to_owned()))
                    }
                    "pick_wallpaper" => {
                        let path = pick_custom_wallpaper_file()?;
                        apply_wallpaper_path(&path).map(|_| Some(path.display().to_string()))
                    }
                    _ => {
                        let orig = self.cfg.original_wallpaper.as_ref()?;
                        apply_wallpaper_path(Path::new(orig)).map(|_| None)
                    }
                };
                let Ok(active) = applied else {
                    return Some("window.__velorError()".to_owned());
                };
                update_config_atomic(&file, |mut latest| {
                    latest.original_wallpaper = latest.original_wallpaper.or(previous);
                    latest.active_wallpaper = active;
                    Some(latest)
                })
            }
            "open_config" => {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(&self.paths.config_dir)
                    .spawn();
                return None;
            }
            _ => return None,
        };
        let Ok(next) = result else {
            return Some("window.__velorError()".to_owned());
        };
        let locale_changed = self.cfg.locale != next.locale;
        self.cfg = next;
        if locale_changed {
            self.i18n = I18nService::new(&self.cfg.locale, Some(&self.paths.locales_dir));
        }
        // The file is committed. The core may be offline, and its watcher also
        // observes the rename, so IPC must not block the window or the success toast.
        let _ = self.ipc.send(IpcCommand::ReloadConfig);
        if cmd != "save" || locale_changed {
            return Some(format!("window.__velorHydrate({})", self.state_json()));
        }
        Some("window.__velorToast()".to_owned())
    }
}

pub(crate) fn extract_preview_icon(path: &str) -> Option<String> {
    let icon = win_platform::icons::extract_app_icon_styled(path, 56, false)?;
    let width = icon.width;
    let height = icon.height;
    let row_size = usize::try_from(width.checked_mul(4)?).ok()?;
    let mut raw = Vec::with_capacity((row_size + 1).checked_mul(height as usize)?);
    for y in 0..height {
        raw.push(0);
        for x in 0..width {
            let index = ((y * width + x) * 4) as usize;
            let rgba = &icon.pixels_rgba[index..index + 4];
            raw.extend_from_slice(rgba);
        }
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut encoder, &raw).ok()?;
    let compressed = encoder.finish().ok()?;
    let mut png = Vec::with_capacity(compressed.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    append_png_chunk(&mut png, b"IHDR", &header);
    append_png_chunk(&mut png, b"IDAT", &compressed);
    append_png_chunk(&mut png, b"IEND", &[]);
    use base64::Engine as _;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

fn append_png_chunk(target: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    target.extend_from_slice(&(data.len() as u32).to_be_bytes());
    target.extend_from_slice(name);
    target.extend_from_slice(data);
    let mut crc = crc32fast::Hasher::new();
    crc.update(name);
    crc.update(data);
    target.extend_from_slice(&crc.finalize().to_be_bytes());
}

fn merge_settings(latest: VelorConfig, msg: &Value) -> Option<VelorConfig> {
    let incoming = msg.get("config")?.as_object()?;
    let mut merged = serde_json::to_value(&latest).ok()?;
    let current = merged.as_object_mut()?;
    let mut set_key = |key: &str| {
        // Only the dock owns pin order and import/onboarding state.
        if !matches!(
            key,
            "pinned_apps" | "pins_imported" | "onboarding_completed" | "schema_version"
        ) {
            *current.get_mut(key)? = incoming.get(key)?.clone();
        }
        Some(())
    };
    if let Some(keys) = msg.get("keys") {
        for key in keys.as_array()? {
            set_key(key.as_str()?)?;
        }
    } else {
        for key in incoming.keys() {
            set_key(key)?;
        }
    }
    serde_json::from_value(merged).ok()
}

pub use assets::serve_asset;

#[path = "assets.rs"]
mod assets;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wheel_labels_reach_the_embedded_settings_page() {
        for key in [
            "settings-wheel",
            "settings-wheel-bar",
            "settings-wheel-pill",
            "settings-wheel-volume",
            "settings-wheel-desktops",
            "settings-wheel-track",
            "settings-wheel-off",
        ] {
            assert!(I18N_KEYS.contains(&key), "{key}");
            for lang in ["ru", "en"] {
                assert_ne!(I18nService::new(lang, None).text(key), key);
            }
        }
    }

    #[test]
    fn all_settings_ui_keys_are_exported_and_localized() {
        let ui_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut required: Vec<String> = [
            "auto-day",
            "auto-night",
            "auto-day-hour",
            "auto-night-hour",
            "stack-downloads",
            "stack-screenshots",
            "stack-desktop",
            "settings-snap-overlay",
            "settings-desktop-pill",
            "settings-notifications-button",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        for entry in std::fs::read_dir(&ui_dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("js") {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            let mut rest = src.as_str();
            while let Some(pos) = rest.find("t(\"") {
                let after = &rest[pos + 3..];
                if let Some(end) = after.find('"') {
                    let prev_ok = pos == 0
                        || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                            && rest.as_bytes()[pos - 1] != b'_';
                    let key = &after[..end];
                    if prev_ok
                        && !key.is_empty()
                        && key
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                    {
                        required.push(key.to_owned());
                    }
                }
                rest = after;
            }
        }
        required.sort();
        required.dedup();
        let ru = I18nService::new("ru", None);
        let en = I18nService::new("en", None);
        for key in required {
            assert!(
                I18N_KEYS.contains(&key.as_str()),
                "missing from I18N_KEYS: {key}"
            );
            assert_ne!(ru.text(&key), key, "missing ru translation: {key}");
            assert_ne!(en.text(&key), key, "missing en translation: {key}");
        }
    }

    #[test]
    fn embedded_page_serves_every_local_script_and_stylesheet() {
        let page = include_str!("../ui/index.html");
        for name in page
            .split('"')
            .filter(|s| s.ends_with(".css") || s.ends_with(".js"))
        {
            let (body, mime) = serve_asset(name);
            assert!(!body.is_empty(), "{name}");
            assert!(mime.contains(if name.ends_with(".css") {
                "text/css"
            } else {
                "javascript"
            }));
        }
    }
    #[test]
    fn stale_settings_keep_dock_pins_and_unedited_keys() {
        let latest = VelorConfig {
            pinned_apps: vec!["new.exe".into()],
            active_theme: "rose_quartz".into(),
            ..Default::default()
        };
        let mut request = json!({
            "config": {"pinned_apps": ["old.exe"], "active_theme":"oled_stealth", "dock_opacity": 0.45},
            "keys": ["dock_opacity"]
        });
        let result = merge_settings(latest.clone(), &request).unwrap();
        assert_eq!(result.active_theme, latest.active_theme);
        assert_eq!(result.pinned_apps, latest.pinned_apps);
        assert_eq!(result.dock_opacity, 0.45);
        request.as_object_mut().unwrap().remove("keys");
        let legacy = merge_settings(latest.clone(), &request).unwrap();
        assert_eq!(legacy.pinned_apps, latest.pinned_apps);
        assert_eq!(legacy.active_theme, "oled_stealth");
        request["keys"] = json!(["dock_blur"]);
        assert!(merge_settings(latest, &request).is_none());
    }
}
