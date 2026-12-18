use config::ThemeConfig;
use config::schema::GlowColorMode;
use core_types::{DockPosition, LayoutMode, TaskbarMode};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::ipc_handler::load_active_theme;
use crate::settings_controls::{
    CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_group_toggle,
    push_grouped_card, push_half_action_button, push_heading, push_row_divider, push_segmented,
    push_slider, push_theme_preview_card,
};
use crate::settings_wallpapers::{
    apply_wallpaper_preset, build_wallpapers_tab, pick_and_apply_custom_wallpaper,
    restore_original_wallpaper,
};
use crate::state::VelorAppState;

pub fn build_tab_ui(
    tab: usize,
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
        3 => crate::settings_animations::build_animations_tab(p, i18n, guard, cmds, hits),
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
    push_heading(i18n.text("settings-tab-appearance"), 22.0, p, cmds);
    for (i, id) in ThemeConfig::builtin_ids().iter().enumerate() {
        let Ok(t) = ThemeConfig::builtin(id) else {
            continue;
        };
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let (x, y, w) = (CONTENT_X + col * 180.0, 58.0 + row * 108.0, 168.0);
        let active = guard.config.active_theme == *id;
        push_theme_preview_card(x, y, w, id, &t, active, p, cmds);
        hits.push(ControlRegion {
            x,
            y,
            w,
            h: 96.0,
            action: ControlAction::SelectTheme((*id).to_owned()),
        });
    }
    push_grouped_card(396.0, 44.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-uniform-icons"),
        guard.config.uniform_macos_icons,
        396.0,
        44.0,
        ControlAction::ToggleUniformIcons,
        p,
        cmds,
        hits,
    );
}

fn build_dock_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_heading(i18n.text("settings-tab-dock"), 22.0, p, cmds);
    push_grouped_card(54.0, 160.0, p, cmds);
    build_dock_sliders(p, i18n, guard, cmds, hits);

    let layouts = [
        (i18n.text("layout-short-dual-bar"), LayoutMode::DualBar),
        (
            i18n.text("layout-short-floating-dock"),
            LayoutMode::FloatingDock,
        ),
        (
            i18n.text("layout-short-full-taskbar"),
            LayoutMode::FullTaskbar,
        ),
        (
            i18n.text("layout-short-split-islands"),
            LayoutMode::SplitIslands,
        ),
    ];
    push_segmented(
        224.0,
        &layouts,
        |l| guard.config.layout == *l,
        ControlAction::SetLayout,
        p,
        cmds,
        hits,
    );

    let positions = [
        (i18n.text("pos-bottom"), DockPosition::Bottom),
        (i18n.text("pos-top"), DockPosition::Top),
        (i18n.text("pos-left"), DockPosition::Left),
        (i18n.text("pos-right"), DockPosition::Right),
    ];
    push_segmented(
        264.0,
        &positions,
        |pos| guard.config.position == *pos,
        ControlAction::SetPosition,
        p,
        cmds,
        hits,
    );

    build_dock_toggles(p, i18n, guard, cmds, hits);
}

fn build_dock_toggles(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_grouped_card(306.0, 168.0, p, cmds);
    push_group_toggle(
        i18n.text("cc-replace-taskbar"),
        guard.config.taskbar_mode == TaskbarMode::ReplaceWindows,
        306.0,
        42.0,
        ControlAction::ToggleReplaceTaskbar,
        p,
        cmds,
        hits,
    );
    push_row_divider(348.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-smart-autohide"),
        guard.config.smart_autohide,
        348.0,
        42.0,
        ControlAction::ToggleSmartAutoHide,
        p,
        cmds,
        hits,
    );
    push_row_divider(390.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-window-previews"),
        guard.config.window_previews_enabled,
        390.0,
        42.0,
        ControlAction::ToggleWindowPreviews,
        p,
        cmds,
        hits,
    );
    push_row_divider(432.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-topbar-transparent"),
        guard.config.top_bar_transparent,
        432.0,
        42.0,
        ControlAction::ToggleTopBarTransparent,
        p,
        cmds,
        hits,
    );
}

fn build_dock_sliders(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let icon_ratio = ((guard.config.icon_size_dip - 36.0) / 32.0).clamp(0.0, 1.0);
    let mag_ratio = ((guard.config.magnification_scale - 1.0) / 0.8).clamp(0.0, 1.0);
    let sp_ratio = ((guard.config.icon_spacing_dip - 2.0) / 14.0).clamp(0.0, 1.0);
    push_slider(
        i18n.text("settings-icon-size"),
        format!("{:.0} px", guard.config.icon_size_dip),
        62.0,
        icon_ratio,
        ControlAction::SliderIconSize,
        p,
        cmds,
        hits,
    );
    push_row_divider(108.0, p, cmds);
    push_slider(
        i18n.text("settings-magnification"),
        format!("{:.2}x", guard.config.magnification_scale),
        116.0,
        mag_ratio,
        ControlAction::SliderMag,
        p,
        cmds,
        hits,
    );
    push_row_divider(161.0, p, cmds);
    push_slider(
        i18n.text("settings-spacing"),
        format!("{:.0} px", guard.config.icon_spacing_dip),
        169.0,
        sp_ratio,
        ControlAction::SliderSpacing,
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
    push_heading(i18n.text("settings-tab-system"), 22.0, p, cmds);
    push_grouped_card(58.0, 176.0, p, cmds);
    push_group_toggle(
        i18n.text("cc-game-guard"),
        guard.config.game_guard.enabled,
        58.0,
        44.0,
        ControlAction::ToggleGameGuard,
        p,
        cmds,
        hits,
    );
    push_row_divider(102.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-oled-care"),
        guard.config.display.oled_care_enabled,
        102.0,
        44.0,
        ControlAction::ToggleOledCare,
        p,
        cmds,
        hits,
    );
    push_row_divider(146.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-multi-monitor"),
        guard.config.display.multi_monitor_bars,
        146.0,
        44.0,
        ControlAction::ToggleMultiMonitorBars,
        p,
        cmds,
        hits,
    );
    push_row_divider(190.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-all-monitor-windows"),
        guard.config.display.show_windows_all_monitors,
        190.0,
        44.0,
        ControlAction::ToggleAllMonitorWindows,
        p,
        cmds,
        hits,
    );

    let langs = [
        ("Русский".to_owned(), "ru".to_owned()),
        ("English".to_owned(), "en".to_owned()),
        ("Auto".to_owned(), "auto".to_owned()),
    ];
    push_segmented(
        250.0,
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
        300.0,
        258.0,
        ControlAction::ImportWindowsPins,
        p,
        cmds,
        hits,
    );
    push_half_action_button(
        i18n.text("settings-export-diagnostics"),
        CONTENT_X + 270.0,
        300.0,
        258.0,
        ControlAction::ExportDiagnosticBundle,
        p,
        cmds,
        hits,
    );
    push_telemetry_card(p, i18n, guard, cmds);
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
    push_grouped_card(354.0, 68.0, p, cmds);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: i18n.text("settings-telemetry"),
            x: (CONTENT_X + 16.0) * s,
            y: 363.0 * s,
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
            y: 389.0 * s,
            w: (CONTENT_W - 32.0) * s,
            h: 24.0 * s,
            color: p.fg,
            size_px: 13.0 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
}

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
        ControlAction::SelectWallpaper(id) => apply_wallpaper_preset(id, guard),
        ControlAction::PickCustomWallpaper => pick_and_apply_custom_wallpaper(guard),
        ControlAction::RestoreOriginalWallpaper => restore_original_wallpaper(guard),
        ControlAction::SliderIconSize => guard.config.icon_size_dip = 36.0 + ratio * 32.0,
        ControlAction::SliderMag => guard.config.magnification_scale = 1.0 + ratio * 0.8,
        ControlAction::SliderSpacing => guard.config.icon_spacing_dip = 2.0 + ratio * 14.0,
        ControlAction::SetLayout(layout) => {
            guard.config.layout = *layout;
            guard.island_width_spring = physics::Spring::new(0.0);
        }
        ControlAction::SetPosition(pos) => {
            guard.config.position = *pos;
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
        ControlAction::ImportWindowsPins => import_windows_pins(guard),
        ControlAction::ExportDiagnosticBundle => export_diagnostics_zip(guard),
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
        _ => {}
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
    let out_zip = paths.data_dir.join("velor_diagnostics.zip");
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
