use config::ThemeConfig;
use config::schema::AnimationPreset;
use core_types::{DockPosition, LayoutMode, TaskbarMode};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::ipc_handler::load_active_theme;
use crate::settings_controls::{
    CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_half_action_button,
    push_heading, push_segmented, push_slider, push_theme_preview_card, push_toggle,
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
        3 => build_animations_tab(p, i18n, guard, cmds, hits),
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
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let (x, y, w, h) = (CONTENT_X + col * 270.0, 62.0 + row * 96.0, 258.0, 84.0);
        let active = guard.config.active_theme == *id;
        push_theme_preview_card(x, y, w, h, id, &t, active, p, cmds);
        hits.push(ControlRegion {
            x,
            y,
            w,
            h,
            action: ControlAction::SelectTheme((*id).to_owned()),
        });
    }
    push_toggle(
        i18n.text("settings-uniform-icons"),
        guard.config.uniform_macos_icons,
        452.0,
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
        252.0,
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
        304.0,
        &positions,
        |pos| guard.config.position == *pos,
        ControlAction::SetPosition,
        p,
        cmds,
        hits,
    );

    push_toggle(
        i18n.text("cc-replace-taskbar"),
        guard.config.taskbar_mode == TaskbarMode::ReplaceWindows,
        362.0,
        ControlAction::ToggleReplaceTaskbar,
        p,
        cmds,
        hits,
    );
    push_toggle(
        i18n.text("settings-smart-autohide"),
        guard.config.smart_autohide,
        420.0,
        ControlAction::ToggleSmartAutoHide,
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
    push_slider(
        i18n.text("settings-magnification"),
        format!("{:.2}x", guard.config.magnification_scale),
        122.0,
        mag_ratio,
        ControlAction::SliderMag,
        p,
        cmds,
        hits,
    );
    push_slider(
        i18n.text("settings-spacing"),
        format!("{:.0} px", guard.config.icon_spacing_dip),
        182.0,
        sp_ratio,
        ControlAction::SliderSpacing,
        p,
        cmds,
        hits,
    );
}

fn build_animations_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_heading(i18n.text("settings-tab-animations"), 22.0, p, cmds);
    let presets = [
        ("Airy".to_owned(), AnimationPreset::Airy),
        ("macOS".to_owned(), AnimationPreset::MacOs),
        ("Snappy".to_owned(), AnimationPreset::Snappy),
        ("Reduce".to_owned(), AnimationPreset::ReduceMotion),
    ];
    push_segmented(
        76.0,
        &presets,
        |pr| guard.config.animation_preset == *pr,
        ControlAction::SetPreset,
        p,
        cmds,
        hits,
    );
    push_toggle(
        i18n.text("settings-screenshot-friendly"),
        guard.config.screenshot_friendly,
        142.0,
        ControlAction::ToggleScreenshotFriendly,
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
    push_toggle(
        i18n.text("cc-game-guard"),
        guard.config.game_guard.enabled,
        60.0,
        ControlAction::ToggleGameGuard,
        p,
        cmds,
        hits,
    );
    push_toggle(
        i18n.text("settings-oled-care"),
        guard.config.display.oled_care_enabled,
        112.0,
        ControlAction::ToggleOledCare,
        p,
        cmds,
        hits,
    );
    push_toggle(
        i18n.text("settings-multi-monitor"),
        guard.config.display.multi_monitor_bars,
        164.0,
        ControlAction::ToggleMultiMonitorBars,
        p,
        cmds,
        hits,
    );
    push_toggle(
        i18n.text("settings-all-monitor-windows"),
        guard.config.display.show_windows_all_monitors,
        216.0,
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
        270.0,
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
        316.0,
        258.0,
        ControlAction::ImportWindowsPins,
        p,
        cmds,
        hits,
    );
    push_half_action_button(
        i18n.text("settings-export-diagnostics"),
        CONTENT_X + 270.0,
        316.0,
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
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: CONTENT_X * s,
            y: 368.0 * s,
            w: CONTENT_W * s,
            h: 72.0 * s,
            radius: 12.0 * s,
            fill: [1.0, 1.0, 1.0, 0.07 * p.alpha],
            border: [1.0, 1.0, 1.0, 0.14 * p.alpha],
        },
        OverlayDrawCmd::Text {
            text: i18n.text("settings-telemetry"),
            x: (CONTENT_X + 16.0) * s,
            y: 378.0 * s,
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
            y: 404.0 * s,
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
    let ratio = ((lx - CONTENT_X) / CONTENT_W).clamp(0.0, 1.0);
    match action {
        ControlAction::SelectTheme(id) => {
            guard.config.active_theme = id.clone();
            *theme = load_active_theme(&guard.config, guard.safe_mode);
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
        ControlAction::ExportDiagnosticBundle => export_diagnostics_zip(guard),
        ControlAction::ImportWindowsPins => {
            let pins = win_platform::taskbar_pins::read_windows_taskbar_pins();
            for pin in pins {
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
        ControlAction::SetLocale(loc) => {
            guard.config.locale = loc.clone();
            *i18n = I18nService::new(loc, Some(locales_dir));
            guard.recycle_bin_title = i18n.text("tray-recycle-bin");
            guard.drop_hint_label = i18n.text("dock-drop-add");
            guard.refresh_apps();
        }
    }
    guard.config_dirty = true;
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
