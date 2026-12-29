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
    query_current_wallpaper, resolve_bundled_wallpaper,
};

const I18N_KEYS: &[&str] = &[
    "app-name",
    "settings-search",
    "settings-search-empty",
    "settings-tab-appearance",
    "settings-tab-wallpapers",
    "settings-tab-dock",
    "settings-tab-animations",
    "settings-tab-display",
    "settings-tab-system",
    "settings-live-badge",
    "settings-offline-badge",
    "settings-saved-badge",
    "settings-preview-hint",
    "vibes-heading",
    "vibes-desc",
    "vibe-tahoe",
    "vibe-cyber",
    "vibe-rain",
    "vibe-studio",
    "themes-heading",
    "settings-uniform-icons",
    "settings-auto-day-night",
    "live-bg-heading",
    "live-bg-desc",
    "live-bg-off",
    "live-bg-mesh",
    "live-bg-aurora",
    "live-bg-rain",
    "live-bg-stars",
    "live-bg-audio",
    "settings-live-speed",
    "wallpaper-section-desc",
    "wallpaper-pick-custom",
    "wallpaper-restore",
    "settings-dock-layout-row",
    "layout-short-dual-bar",
    "layout-short-floating-dock",
    "layout-short-split-islands",
    "layout-short-full-taskbar",
    "settings-dock-pos-row",
    "pos-bottom",
    "pos-top",
    "pos-left",
    "pos-right",
    "menu-taskbar-mode",
    "taskbar-mode-keep",
    "taskbar-mode-replace",
    "settings-win-key",
    "win-key-native",
    "win-key-velor",
    "settings-dock-section",
    "settings-icon-size",
    "settings-spacing",
    "settings-magnification",
    "settings-mag-radius",
    "ind-heading",
    "ind-desc",
    "ind-pill",
    "ind-dot",
    "ind-line",
    "ind-ring",
    "ind-glow",
    "settings-smart-autohide",
    "settings-window-previews",
    "settings-topbar-transparent",
    "settings-section-motion",
    "settings-section-glow",
    "glow-auto",
    "glow-bloom",
    "glow-flow",
    "glow-neon",
    "glow-prism",
    "glow-pulse",
    "glow-off",
    "glow-color-theme",
    "glow-color-icon",
    "glow-color-custom",
    "settings-glow-color",
    "settings-glow-intensity",
    "settings-glow-radius",
    "settings-glow-speed",
    "settings-glow-idle-flow",
    "click-fx-heading",
    "click-fx-desc",
    "click-fx-ripple",
    "click-fx-pulse",
    "click-fx-spark",
    "settings-audio-dock",
    "settings-click-ripple",
    "settings-screenshot-friendly",
    "settings-section-monitors",
    "settings-multi-monitor",
    "settings-all-monitor-windows",
    "settings-virtual-desktops",
    "cc-game-guard",
    "settings-per-monitor-guard",
    "settings-section-oled",
    "settings-oled-care",
    "settings-oled-dim",
    "settings-perf-hud",
    "settings-telemetry",
    "settings-language",
    "settings-update-channel",
    "settings-section-tools",
    "settings-open-config",
    "settings-reset-defaults",
    "settings-reset-confirm",
    "settings-nav-visual",
    "settings-nav-behavior",
    "settings-nav-system",
    "settings-glass-section",
    "settings-dock-opacity",
    "settings-dock-blur",
    "settings-dock-radius",
    "settings-glass-refraction",
    "settings-glass-chromatic",
    "settings-glass-specular",
    "settings-dock-tint",
    "settings-dock-tint-color",
    "settings-opt-auto",
    "live-bg-intensity",
    "live-bg-interactive",
    "live-bg-bloom",
    "live-bg-detail",
];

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

pub fn serve_asset(path: &str) -> (Vec<u8>, &'static str) {
    match path {
        "index.html" | "" => (
            include_bytes!("../ui/index.html").to_vec(),
            "text/html; charset=utf-8",
        ),
        "signature.css" => (
            include_bytes!("../ui/signature.css").to_vec(),
            "text/css; charset=utf-8",
        ),
        "prism.css" => (
            include_bytes!("../ui/prism.css").to_vec(),
            "text/css; charset=utf-8",
        ),
        "prism.js" => (
            include_bytes!("../ui/prism.js").to_vec(),
            "application/javascript; charset=utf-8",
        ),
        "style.css" => (
            include_bytes!("../ui/style.css").to_vec(),
            "text/css; charset=utf-8",
        ),
        "app.js" => (
            include_bytes!("../ui/app.js").to_vec(),
            "application/javascript; charset=utf-8",
        ),
        "live-stage.js" => (
            include_bytes!("../ui/live-stage.js").to_vec(),
            "application/javascript; charset=utf-8",
        ),
        "icons.js" => (
            include_bytes!("../ui/icons.js").to_vec(),
            "application/javascript; charset=utf-8",
        ),
        "assets/sonoma.jpg" => (
            include_bytes!("../../../assets/wallpapers/sonoma_horizon.jpg").to_vec(),
            "image/jpeg",
        ),
        "assets/logo.png" => (
            include_bytes!("../../../assets/branding/velor-icon.png").to_vec(),
            "image/png",
        ),
        "assets/branding/wizard_banner.bmp" => (
            include_bytes!("../../../assets/branding/wizard_banner.bmp").to_vec(),
            "image/bmp",
        ),
        "assets/previews/live_mesh.png" => (
            include_bytes!("../../../assets/previews/live_mesh.png").to_vec(),
            "image/png",
        ),
        "assets/previews/live_aurora.png" => (
            include_bytes!("../../../assets/previews/live_aurora.png").to_vec(),
            "image/png",
        ),
        "assets/previews/live_rain.png" => (
            include_bytes!("../../../assets/previews/live_rain.png").to_vec(),
            "image/png",
        ),
        "assets/previews/live_stars.png" => (
            include_bytes!("../../../assets/previews/live_stars.png").to_vec(),
            "image/png",
        ),
        other => {
            if let Some(id) = other
                .strip_prefix("assets/wallpapers/")
                .and_then(|s| s.strip_suffix(".jpg"))
                && let Some(p) = resolve_bundled_wallpaper(id)
                && let Ok(bytes) = std::fs::read(p)
            {
                return (bytes, "image/jpeg");
            }
            (Vec::new(), "application/octet-stream")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
