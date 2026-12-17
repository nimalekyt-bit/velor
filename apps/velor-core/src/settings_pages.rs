use config::ThemeConfig;
use config::schema::AnimationPreset;
use core_types::{DockPosition, LayoutMode, TaskbarMode};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::ipc_handler::load_active_theme;
use crate::settings_controls::{
    ControlAction, ControlRegion, ThemePalette, push_heading, push_segmented, push_slider,
    push_toggle,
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
        1 => build_dock_tab(p, i18n, guard, cmds, hits),
        2 => build_animations_tab(p, i18n, guard, cmds, hits),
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
    let s = p.s;
    for (i, id) in ThemeConfig::builtin_ids().iter().enumerate() {
        let Ok(t) = ThemeConfig::builtin(id) else {
            continue;
        };
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let (x, y, w, h) = (218.0 + col * 252.0, 62.0 + row * 96.0, 238.0, 82.0);
        let active = guard.config.active_theme == *id;
        let border = if active {
            p.accent
        } else {
            [1.0, 1.0, 1.0, 0.16 * p.alpha]
        };
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            radius: 13.0 * s,
            fill: [1.0, 1.0, 1.0, if active { 0.15 } else { 0.06 } * p.alpha],
            border,
        });
        push_mini_theme_preview(x + 10.0, y + 12.0, s, p.alpha, &t, cmds);
        cmds.push(OverlayDrawCmd::Text {
            text: t.name,
            x: (x + 100.0) * s,
            y: (y + 22.0) * s,
            w: 126.0 * s,
            h: 38.0 * s,
            color: p.fg,
            size_px: 13.0 * s,
            bold: active,
            align: OverlayTextAlign::Left,
        });
        hits.push(ControlRegion {
            x,
            y,
            w,
            h,
            action: ControlAction::SelectTheme((*id).to_owned()),
        });
    }
}

fn push_mini_theme_preview(
    x: f32,
    y: f32,
    s: f32,
    alpha: f32,
    t: &ThemeConfig,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let pw = 80.0;
    let ph = 58.0;
    let bg_top = [
        0.10 + t.accent_color[0] * 0.25,
        0.18 + t.accent_color[1] * 0.25,
        0.42 + t.accent_color[2] * 0.35,
        alpha,
    ];
    let bg_bot = [0.04, 0.08, 0.20, alpha];
    cmds.extend([
        OverlayDrawCmd::GradientPill {
            x: x * s,
            y: y * s,
            w: pw * s,
            h: ph * s,
            radius: 9.0 * s,
            top: bg_top,
            bottom: bg_bot,
            border: [1.0, 1.0, 1.0, 0.22 * alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + 8.0) * s,
            y: (y + 38.0) * s,
            w: 64.0 * s,
            h: 14.0 * s,
            radius: 5.5 * s,
            fill: [
                t.tint_color[0],
                t.tint_color[1],
                t.tint_color[2],
                0.88 * alpha,
            ],
            border: [t.rim_color[0], t.rim_color[1], t.rim_color[2], 0.75 * alpha],
        },
    ]);
    let dots = [
        [0.98, 0.40, 0.36, alpha],
        [
            t.accent_color[0],
            t.accent_color[1],
            t.accent_color[2],
            alpha,
        ],
        [0.96, 0.78, 0.24, alpha],
        [0.32, 0.84, 0.48, alpha],
    ];
    for (idx, col) in dots.iter().enumerate() {
        cmds.push(OverlayDrawCmd::Circle {
            cx: (x + 19.0 + idx as f32 * 14.0) * s,
            cy: (y + 45.0) * s,
            r: 4.0 * s,
            fill: *col,
        });
    }
}

fn build_dock_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_heading(i18n.text("settings-tab-dock"), 22.0, p, cmds);
    let icon_ratio = ((guard.config.icon_size_dip - 36.0) / 32.0).clamp(0.0, 1.0);
    let mag_ratio = ((guard.config.magnification_scale - 1.0) / 0.8).clamp(0.0, 1.0);
    let sp_ratio = ((guard.config.icon_spacing_dip - 2.0) / 14.0).clamp(0.0, 1.0);

    push_slider(
        i18n.text("settings-icon-size"),
        format!("{:.0} px", guard.config.icon_size_dip),
        68.0,
        icon_ratio,
        ControlAction::SliderIconSize,
        p,
        cmds,
        hits,
    );
    push_slider(
        i18n.text("settings-magnification"),
        format!("{:.2}x", guard.config.magnification_scale),
        134.0,
        mag_ratio,
        ControlAction::SliderMag,
        p,
        cmds,
        hits,
    );
    push_slider(
        i18n.text("settings-spacing"),
        format!("{:.0} px", guard.config.icon_spacing_dip),
        200.0,
        sp_ratio,
        ControlAction::SliderSpacing,
        p,
        cmds,
        hits,
    );

    let layouts = [
        (i18n.text("layout-dual-bar"), LayoutMode::DualBar),
        (i18n.text("layout-floating-dock"), LayoutMode::FloatingDock),
        (i18n.text("layout-full-taskbar"), LayoutMode::FullTaskbar),
        (i18n.text("layout-split-islands"), LayoutMode::SplitIslands),
    ];
    push_segmented(
        276.0,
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
        334.0,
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
        398.0,
        ControlAction::ToggleReplaceTaskbar,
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
        80.0,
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
        152.0,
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
        72.0,
        ControlAction::ToggleGameGuard,
        p,
        cmds,
        hits,
    );
    push_toggle(
        i18n.text("settings-oled-care"),
        guard.config.display.oled_care_enabled,
        134.0,
        ControlAction::ToggleOledCare,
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
        204.0,
        &langs,
        |l| guard.config.locale == *l,
        ControlAction::SetLocale,
        p,
        cmds,
        hits,
    );

    let s = p.s;
    let snap = guard.snapshot(p.theme.material);
    let stats_line = format!(
        "{:.0} FPS  |  GPU {:.2} ms  |  RAM {:.1} MB  |  {} windows",
        snap.fps_estimate, snap.gpu_frame_ms, snap.working_set_mb, snap.window_count
    );
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: 218.0 * s,
        y: 280.0 * s,
        w: 492.0 * s,
        h: 76.0 * s,
        radius: 12.0 * s,
        fill: [1.0, 1.0, 1.0, 0.08 * p.alpha],
        border: [1.0, 1.0, 1.0, 0.16 * p.alpha],
    });
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("settings-telemetry"),
        x: 234.0 * s,
        y: 290.0 * s,
        w: 300.0 * s,
        h: 20.0 * s,
        color: p.sub,
        size_px: 12.0 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    cmds.push(OverlayDrawCmd::Text {
        text: stats_line,
        x: 234.0 * s,
        y: 318.0 * s,
        w: 460.0 * s,
        h: 24.0 * s,
        color: p.fg,
        size_px: 13.5 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });
}

pub fn apply_control_action(
    action: &ControlAction,
    lx: f32,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    i18n: &mut I18nService,
    locales_dir: &std::path::Path,
) {
    let ratio = ((lx - 218.0) / 492.0).clamp(0.0, 1.0);
    match action {
        ControlAction::SelectTheme(id) => {
            guard.config.active_theme = id.clone();
            *theme = load_active_theme(&guard.config, guard.safe_mode);
        }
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
        ControlAction::ToggleScreenshotFriendly => {
            guard.config.screenshot_friendly = !guard.config.screenshot_friendly;
        }
        ControlAction::ToggleGameGuard => {
            guard.config.game_guard.enabled = !guard.config.game_guard.enabled;
        }
        ControlAction::ToggleOledCare => {
            guard.config.display.oled_care_enabled = !guard.config.display.oled_care_enabled;
        }
        ControlAction::SetLocale(loc) => {
            guard.config.locale = loc.clone();
            *i18n = I18nService::new(loc, Some(locales_dir));
        }
    }
    guard.config_dirty = true;
}
