use config::ThemeConfig;
use config::schema::GlowColorMode;
use core_types::{DockPosition, LayoutMode, TaskbarMode};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::ipc_handler::load_active_theme;
use crate::settings_controls::{
    CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_group_toggle,
    push_grouped_card, push_half_action_button, push_heading, push_row_divider, push_segmented,
};
use crate::settings_dock::build_dock_tab;
use crate::settings_theme_cards::push_theme_preview_card;
use crate::settings_wallpapers::{
    apply_wallpaper_preset, build_wallpapers_tab, pick_and_apply_custom_wallpaper,
    restore_original_wallpaper,
};
use crate::state::VelorAppState;

pub fn build_tab_ui(
    tab: usize,
    time_sec: f32,
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    match tab {
        0 => build_appearance_tab(p, i18n, guard, cmds, hits),
        1 => build_wallpapers_tab(p, i18n, guard, cmds, hits),
        2 => build_dock_tab(p, i18n, guard, cmds, hits),
        3 => crate::settings_animations::build_animations_tab(time_sec, p, i18n, guard, cmds, hits),
        _ => build_system_tab(p, i18n, guard, cmds, hits),
    }
}

fn build_appearance_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_heading(i18n.text("settings-tab-appearance"), 12.0, p, cmds);
    crate::settings_controls::push_section_label(i18n.text("vibes-heading"), 62.0, p, cmds);
    crate::settings_previews::push_desc_text(i18n.text("vibes-desc"), 81.0, p, cmds);
    crate::vibes::push_vibe_strip(104.0, p, i18n, guard, cmds, hits);
    crate::settings_controls::push_section_label(i18n.text("themes-heading"), 154.0, p, cmds);
    for (i, id) in ThemeConfig::builtin_ids().iter().enumerate() {
        let Ok(t) = ThemeConfig::builtin(id) else {
            continue;
        };
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let (x, y, w) = (CONTENT_X + col * 154.5, 178.0 + row * 86.0, 142.0);
        let active = guard.config.active_theme == *id;
        push_theme_preview_card(x, y, w, id, &t, active, p, cmds);
        hits.push(ControlRegion {
            x,
            y,
            w,
            h: 76.0,
            action: ControlAction::SelectTheme((*id).to_owned()),
        });
    }
    push_grouped_card(446.0, 84.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-uniform-icons"),
        guard.config.uniform_macos_icons,
        446.0,
        42.0,
        ControlAction::ToggleUniformIcons,
        p,
        cmds,
        hits,
    );
    push_row_divider(488.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-auto-day-night"),
        guard.config.auto_profiles.day_night_enabled,
        488.0,
        42.0,
        ControlAction::ToggleAutoDayNight,
        p,
        cmds,
        hits,
    );
    push_half_action_button(
        i18n.text("settings-import-theme"),
        CONTENT_X,
        544.0,
        296.0,
        ControlAction::ImportThemePackage,
        p,
        cmds,
        hits,
    );
    push_half_action_button(
        i18n.text("settings-export-theme"),
        CONTENT_X + 310.0,
        544.0,
        296.0,
        ControlAction::ExportThemePackage,
        p,
        cmds,
        hits,
    );
}

fn build_system_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_heading(i18n.text("settings-tab-system"), 12.0, p, cmds);
    let rows = [
        (
            "cc-game-guard",
            guard.config.game_guard.enabled,
            ControlAction::ToggleGameGuard,
        ),
        (
            "settings-oled-care",
            guard.config.display.oled_care_enabled,
            ControlAction::ToggleOledCare,
        ),
        (
            "settings-multi-monitor",
            guard.config.display.multi_monitor_bars,
            ControlAction::ToggleMultiMonitorBars,
        ),
        (
            "settings-all-monitor-windows",
            guard.config.display.show_windows_all_monitors,
            ControlAction::ToggleAllMonitorWindows,
        ),
        (
            "settings-virtual-desktops",
            guard.config.virtual_desktop_filter,
            ControlAction::ToggleVirtualDesktopFilter,
        ),
        (
            "settings-perf-hud",
            guard.config.perf_hud_enabled,
            ControlAction::TogglePerfHud,
        ),
    ];
    let row_h = 36.0;
    push_grouped_card(62.0, row_h * rows.len() as f32, p, cmds);
    for (i, (key, on, action)) in rows.into_iter().enumerate() {
        let y = 62.0 + i as f32 * row_h;
        if i > 0 {
            push_row_divider(y, p, cmds);
        }
        push_group_toggle(i18n.text(key), on, y, row_h, action, p, cmds, hits);
    }

    let langs = [
        ("Русский".to_owned(), "ru".to_owned()),
        ("English".to_owned(), "en".to_owned()),
        ("Auto".to_owned(), "auto".to_owned()),
    ];
    push_segmented(
        290.0,
        &langs,
        |l| guard.config.locale == *l,
        ControlAction::SetLocale,
        p,
        cmds,
        hits,
    );
    push_half_action_button(
        i18n.text("settings-import-pins"),
        CONTENT_X,
        336.0,
        258.0,
        ControlAction::ImportWindowsPins,
        p,
        cmds,
        hits,
    );
    push_half_action_button(
        i18n.text("settings-export-diagnostics"),
        CONTENT_X + 270.0,
        336.0,
        258.0,
        ControlAction::ExportDiagnosticBundle,
        p,
        cmds,
        hits,
    );
    push_telemetry_card(p, i18n, guard, cmds);
    crate::update_checker::push_update_button(&guard.updater.state(), i18n, 460.0, p, cmds, hits);
}

fn push_telemetry_card(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let snap = guard.snapshot(p.theme.material);
    let stats_line = format!(
        "{:.0} FPS | GPU {:.1} ms | RAM {:.0} MB | {} win | {} disp",
        snap.fps_estimate,
        snap.gpu_frame_ms,
        snap.working_set_mb,
        snap.window_count,
        guard.monitors.len().max(1)
    );
    push_grouped_card(384.0, 68.0, p, cmds);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: i18n.text("settings-telemetry"),
            x: (CONTENT_X + 16.0) * s,
            y: 393.0 * s,
            w: 320.0 * s,
            h: 20.0 * s,
            color: p.sub,
            size_px: 12.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: stats_line,
            x: (CONTENT_X + 16.0) * s,
            y: 419.0 * s,
            w: (CONTENT_W - 32.0) * s,
            h: 24.0 * s,
            color: p.fg,
            size_px: 13.0 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
}

#[allow(clippy::too_many_lines)]
pub fn apply_control_action(
    action: &ControlAction,
    lx: f32,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    i18n: &mut I18nService,
    locales_dir: &std::path::Path,
) {
    let pad = 16.0;
    let ratio = ((lx - (CONTENT_X + pad)) / (CONTENT_W - pad * 2.0)).clamp(0.0, 1.0);
    match action {
        ControlAction::SelectTheme(id) => {
            guard.config.active_theme = id.clone();
            *theme = load_active_theme(&guard.config, guard.safe_mode);
            guard.backdrop_refresh_requested = true;
        }
        ControlAction::ApplyVibe(id) => crate::vibes::apply_vibe(id, guard, theme),
        ControlAction::SetLiveWallpaper(mode) => {
            guard.config.live_wallpaper_mode = *mode;
            guard.backdrop_refresh_requested = true;
        }
        ControlAction::SetIndicatorStyle(style) => guard.config.indicator_style = *style,
        ControlAction::SetClickFxStyle(fx) => {
            guard.config.click_fx_style = *fx;
            guard.config.click_ripple_enabled = *fx != config::schema::ClickFxStyle::Off;
        }
        ControlAction::SelectWallpaper(id) => apply_wallpaper_preset(id, guard),
        ControlAction::PickCustomWallpaper => pick_and_apply_custom_wallpaper(guard),
        ControlAction::RestoreOriginalWallpaper => restore_original_wallpaper(guard),
        ControlAction::SliderIconSize => {
            let r = ((lx - (CONTENT_X + 16.0)) / 238.0).clamp(0.0, 1.0);
            guard.config.icon_size_dip = 36.0 + r * 32.0;
        }
        ControlAction::SliderMag => {
            let r = ((lx - (CONTENT_X + 274.0)) / 238.0).clamp(0.0, 1.0);
            guard.config.magnification_scale = 1.0 + r * 0.8;
        }
        ControlAction::SliderSpacing => guard.config.icon_spacing_dip = 2.0 + ratio * 14.0,
        ControlAction::CyclePosition => {
            guard.config.position = match guard.config.position {
                DockPosition::Bottom => DockPosition::Left,
                DockPosition::Left => DockPosition::Right,
                DockPosition::Right => DockPosition::Top,
                DockPosition::Top => DockPosition::Bottom,
            };
            guard.island_width_spring = physics::Spring::new(0.0);
        }
        ControlAction::CycleLayout => {
            guard.config.layout = match guard.config.layout {
                LayoutMode::DualBar => LayoutMode::FloatingDock,
                LayoutMode::FloatingDock => LayoutMode::FullTaskbar,
                LayoutMode::FullTaskbar => LayoutMode::SplitIslands,
                LayoutMode::SplitIslands => LayoutMode::DualBar,
            };
            guard.island_width_spring = physics::Spring::new(0.0);
        }
        ControlAction::SetPreset(preset) => guard.config.animation_preset = *preset,
        ControlAction::SetGlowEffect(eff) => guard.config.glow_effect = *eff,
        ControlAction::SetGlowColorMode(mode) => guard.config.glow_color_mode = *mode,
        ControlAction::SetGlowCustomColor(rgb) => {
            guard.config.glow_color_mode = GlowColorMode::Custom;
            guard.config.glow_custom_color = *rgb;
        }
        ControlAction::SliderGlowIntensity => guard.config.glow_intensity = ratio * 1.5,
        ControlAction::SliderGlowHue => {
            let r = ((lx - crate::glow_picker::PICKER_X) / crate::glow_picker::PICKER_W)
                .clamp(0.0, 1.0);
            let (_, sat, _) = crate::glow_picker::rgb_to_hsv(guard.config.glow_custom_color);
            guard.config.glow_color_mode = GlowColorMode::Custom;
            guard.config.glow_custom_color = crate::glow_picker::hsv_to_rgb(r, sat.max(0.18), 1.0);
        }
        ControlAction::SliderGlowSat => {
            let r = ((lx - crate::glow_picker::PICKER_X) / crate::glow_picker::PICKER_W)
                .clamp(0.0, 1.0);
            let (hue, _, _) = crate::glow_picker::rgb_to_hsv(guard.config.glow_custom_color);
            guard.config.glow_color_mode = GlowColorMode::Custom;
            guard.config.glow_custom_color = crate::glow_picker::hsv_to_rgb(hue, r, 1.0);
        }
        ControlAction::SliderGlowRadius => {
            let r = ((lx - (CONTENT_X + 16.0)) / 238.0).clamp(0.0, 1.0);
            guard.config.glow_radius = 0.5 + r * 1.1;
        }
        ControlAction::SliderGlowSpeed => {
            let r = ((lx - (CONTENT_X + 274.0)) / 238.0).clamp(0.0, 1.0);
            guard.config.glow_speed = 0.2 + r * 2.3;
        }
        ControlAction::ImportThemePackage => import_velortheme(guard, theme),
        ControlAction::ExportThemePackage => export_velortheme(theme),
        ControlAction::ImportWindowsPins => import_windows_pins(guard),
        ControlAction::ExportDiagnosticBundle => export_diagnostics_zip(guard),
        ControlAction::CheckForUpdates => guard.updater.trigger_check(guard.config.update_channel),
        ControlAction::InstallUpdate(url, sha) => {
            guard.updater.trigger_install(url.clone(), sha.clone());
        }
        ControlAction::OpenUpdateRelease(url) => {
            let _ = win_platform::window_tracker::launch_app(url);
        }
        ControlAction::SetLocale(loc) => {
            guard.config.locale = loc.clone();
            *i18n = I18nService::new(loc, Some(locales_dir));
            guard.recycle_bin_title = i18n.text("tray-recycle-bin");
            guard.drop_hint_label = i18n.text("dock-drop-add");
            guard.refresh_apps();
        }
        other => apply_toggle_action(other, guard),
    }
    guard.config_dirty = true;
}

fn apply_toggle_action(action: &ControlAction, guard: &mut VelorAppState) {
    match action {
        ControlAction::ToggleGlowIdleFlow => {
            guard.config.glow_idle_flow = !guard.config.glow_idle_flow;
        }
        ControlAction::ToggleReplaceTaskbar => {
            if guard.config.taskbar_mode == TaskbarMode::ReplaceWindows {
                guard.config.taskbar_mode = TaskbarMode::KeepWindows;
                let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
            } else {
                guard.config.taskbar_mode = TaskbarMode::ReplaceWindows;
                let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
            }
        }
        ControlAction::ToggleSmartAutoHide => {
            guard.config.smart_autohide = !guard.config.smart_autohide;
        }
        ControlAction::ToggleWindowPreviews => {
            guard.config.window_previews_enabled = !guard.config.window_previews_enabled;
        }
        ControlAction::ToggleTopBarTransparent => {
            guard.config.top_bar_transparent = !guard.config.top_bar_transparent;
        }
        ControlAction::ToggleScreenshotFriendly => {
            guard.config.screenshot_friendly = !guard.config.screenshot_friendly;
        }
        ControlAction::ToggleUniformIcons => {
            guard.config.uniform_macos_icons = !guard.config.uniform_macos_icons;
            guard.icon_cache_dirty = true;
        }
        ControlAction::ToggleGameGuard => {
            guard.config.game_guard.enabled = !guard.config.game_guard.enabled;
        }
        ControlAction::ToggleOledCare => {
            guard.config.display.oled_care_enabled = !guard.config.display.oled_care_enabled;
        }
        ControlAction::ToggleMultiMonitorBars => {
            guard.config.display.multi_monitor_bars = !guard.config.display.multi_monitor_bars;
        }
        ControlAction::ToggleAllMonitorWindows => {
            guard.config.display.show_windows_all_monitors =
                !guard.config.display.show_windows_all_monitors;
            guard.refresh_apps();
        }
        ControlAction::ToggleVirtualDesktopFilter => {
            guard.config.virtual_desktop_filter = !guard.config.virtual_desktop_filter;
            guard.refresh_apps();
        }
        ControlAction::TogglePerfHud => {
            guard.config.perf_hud_enabled = !guard.config.perf_hud_enabled;
        }
        ControlAction::ToggleAutoDayNight => {
            guard.config.auto_profiles.day_night_enabled =
                !guard.config.auto_profiles.day_night_enabled;
        }
        ControlAction::ToggleLiveWallpaperAudio => {
            guard.config.live_wallpaper_audio = !guard.config.live_wallpaper_audio;
        }
        ControlAction::ToggleAudioReactiveDock => {
            guard.config.audio_reactive_dock = !guard.config.audio_reactive_dock;
        }
        ControlAction::ToggleClickRipple => {
            guard.config.click_ripple_enabled = !guard.config.click_ripple_enabled;
        }
        _ => {}
    }
}

fn import_velortheme(guard: &mut VelorAppState, theme: &mut ThemeConfig) {
    let Some(path) = win_platform::file_dialogs::pick_velortheme_open_file() else {
        return;
    };
    let paths = config::VelorPaths::discover();
    match config::theme_package::import_theme_package(
        &path,
        &paths.themes_dir,
        env!("CARGO_PKG_VERSION"),
    ) {
        Ok(loaded) => {
            guard.config.active_theme = loaded.id.clone();
            *theme = loaded;
            guard.backdrop_refresh_requested = true;
            guard.config_dirty = true;
        }
        Err(err) => tracing::warn!(%err, "failed to import .velortheme"),
    }
}

fn export_velortheme(theme: &ThemeConfig) {
    let default_name = format!("{}.velortheme", theme.id);
    let Some(path) = win_platform::file_dialogs::pick_velortheme_save_file(&default_name) else {
        return;
    };
    if let Err(err) = config::theme_package::export_theme_package(theme, &path) {
        tracing::warn!(%err, "failed to export .velortheme");
    }
}

fn import_windows_pins(guard: &mut VelorAppState) {
    for pin in win_platform::taskbar_pins::read_windows_taskbar_pins() {
        let key = pin.to_lowercase();
        if !guard
            .config
            .pinned_apps
            .iter()
            .any(|p| p.to_lowercase() == key)
        {
            guard.config.pinned_apps.push(pin);
        }
    }
    guard.config.pins_imported = true;
    guard.refresh_apps();
}

fn export_diagnostics_zip(guard: &VelorAppState) {
    let paths = config::VelorPaths::discover();
    let out_zip = paths
        .data_dir
        .join("diagnostics")
        .join("velor-diagnostics.zip");
    let snap = guard.perf_metrics(0);
    let report = format!(
        "Velor v{}\nOS: Windows\nMonitors: {}\nFPS: {:.1}\nRAM MB: {:.1}\nWindows: {}\n",
        env!("CARGO_PKG_VERSION"),
        guard.monitors.len(),
        snap.fps,
        snap.handles.working_set_mb,
        guard.apps.len()
    );
    if diagnostics::bundle_export::export_diagnostic_bundle(
        &paths.logs_dir,
        &paths.config_file(),
        &guard.flight,
        &report,
        &out_zip,
    )
    .is_ok()
    {
        win_platform::window_tracker::open_file_location(&out_zip.to_string_lossy());
    }
}
