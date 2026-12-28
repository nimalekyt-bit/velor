use config::ThemeConfig;
use config::schema::{
    AnimationPreset, ClickFxStyle, GlowColorMode, GlowEffect, IndicatorStyle, LiveWallpaperMode,
};
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

pub const CONTENT_X: f32 = 224.0;
pub const CONTENT_W: f32 = 606.0;

#[derive(Debug, Clone)]
pub enum ControlAction {
    SelectTheme(String),
    ApplyVibe(String),
    SelectWallpaper(String),
    SetLiveWallpaper(LiveWallpaperMode),
    ToggleLiveWallpaperAudio,
    SetIndicatorStyle(IndicatorStyle),
    SetClickFxStyle(ClickFxStyle),
    ToggleAudioReactiveDock,
    ToggleClickRipple,
    PickCustomWallpaper,
    RestoreOriginalWallpaper,
    SliderIconSize,
    SliderMag,
    SliderSpacing,
    CyclePosition,
    CycleLayout,
    SetPreset(AnimationPreset),
    SetGlowEffect(GlowEffect),
    SetGlowColorMode(GlowColorMode),
    SetGlowCustomColor([f32; 3]),
    SliderGlowIntensity,
    SliderGlowHue,
    SliderGlowSat,
    SliderGlowRadius,
    SliderGlowSpeed,
    ToggleGlowIdleFlow,
    ToggleReplaceTaskbar,
    ToggleSmartAutoHide,
    ToggleWindowPreviews,
    ToggleTopBarTransparent,
    ToggleScreenshotFriendly,
    ToggleUniformIcons,
    ToggleGameGuard,
    ToggleOledCare,
    ToggleMultiMonitorBars,
    ToggleAllMonitorWindows,
    TogglePerfHud,
    ToggleVirtualDesktopFilter,
    ToggleAutoDayNight,
    ImportThemePackage,
    ExportThemePackage,
    ImportWindowsPins,
    ExportDiagnosticBundle,
    CheckForUpdates,
    OpenUpdateRelease(String),
    InstallUpdate(String, String),
    SetLocale(String),
}

pub struct ControlRegion {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: ControlAction,
}

#[derive(Clone, Copy)]
pub struct ThemePalette<'a> {
    pub s: f32,
    pub dark: bool,
    pub fg: [f32; 4],
    pub sub: [f32; 4],
    pub accent: [f32; 4],
    pub alpha: f32,
    pub theme: &'a ThemeConfig,
    pub toggle_states: Option<&'a std::collections::HashMap<u8, f32>>,
}

#[must_use]
pub const fn is_slider_action(action: &ControlAction) -> bool {
    matches!(
        action,
        ControlAction::SliderIconSize
            | ControlAction::SliderMag
            | ControlAction::SliderSpacing
            | ControlAction::SliderGlowIntensity
            | ControlAction::SliderGlowHue
            | ControlAction::SliderGlowSat
            | ControlAction::SliderGlowRadius
            | ControlAction::SliderGlowSpeed
    )
}

#[must_use]
pub const fn action_toggle_id(action: &ControlAction) -> Option<u8> {
    match action {
        ControlAction::ToggleGlowIdleFlow => Some(1),
        ControlAction::ToggleReplaceTaskbar => Some(2),
        ControlAction::ToggleSmartAutoHide => Some(3),
        ControlAction::ToggleWindowPreviews => Some(4),
        ControlAction::ToggleTopBarTransparent => Some(5),
        ControlAction::ToggleScreenshotFriendly => Some(6),
        ControlAction::ToggleUniformIcons => Some(7),
        ControlAction::ToggleGameGuard => Some(8),
        ControlAction::ToggleOledCare => Some(9),
        ControlAction::ToggleMultiMonitorBars => Some(10),
        ControlAction::ToggleAllMonitorWindows => Some(11),
        ControlAction::TogglePerfHud => Some(12),
        ControlAction::ToggleVirtualDesktopFilter => Some(13),
        ControlAction::ToggleAutoDayNight => Some(14),
        ControlAction::ToggleLiveWallpaperAudio => Some(15),
        ControlAction::ToggleAudioReactiveDock => Some(16),
        ControlAction::ToggleClickRipple => Some(17),
        _ => None,
    }
}

pub fn collect_toggle_targets(guard: &crate::state::VelorAppState) -> [(u8, bool); 17] {
    [
        (1, guard.config.glow_idle_flow),
        (
            2,
            guard.config.taskbar_mode == core_types::TaskbarMode::ReplaceWindows,
        ),
        (3, guard.config.smart_autohide),
        (4, guard.config.window_previews_enabled),
        (5, guard.config.top_bar_transparent),
        (6, guard.config.screenshot_friendly),
        (7, guard.config.uniform_macos_icons),
        (8, guard.config.game_guard.enabled),
        (9, guard.config.display.oled_care_enabled),
        (10, guard.config.display.multi_monitor_bars),
        (11, guard.config.display.show_windows_all_monitors),
        (12, guard.config.perf_hud_enabled),
        (13, guard.config.virtual_desktop_filter),
        (14, guard.config.auto_profiles.day_night_enabled),
        (15, guard.config.live_wallpaper_audio),
        (16, guard.config.audio_reactive_dock),
        (17, guard.config.click_ripple_enabled),
    ]
}

pub fn push_heading(text: String, _y: f32, p: ThemePalette<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = p.s;
    cmds.push(OverlayDrawCmd::Text {
        text,
        x: 286.0 * s,
        y: 12.0 * s,
        w: 440.0 * s,
        h: 28.0 * s,
        color: p.fg,
        size_px: 15.6 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
}

pub fn push_section_label(
    text: String,
    y: f32,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    cmds.push(OverlayDrawCmd::Text {
        text,
        x: CONTENT_X * s,
        y: y * s,
        w: CONTENT_W * s,
        h: 20.0 * s,
        color: p.fg,
        size_px: 12.8 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
}

fn card_surface(p: ThemePalette<'_>) -> ([f32; 4], [f32; 4]) {
    if p.dark {
        (
            [0.20, 0.21, 0.25, 0.92 * p.alpha],
            [1.0, 1.0, 1.0, 0.085 * p.alpha],
        )
    } else {
        (
            [1.0, 1.0, 1.0, 0.96 * p.alpha],
            [0.0, 0.0, 0.0, 0.075 * p.alpha],
        )
    }
}

pub fn push_grouped_card(y: f32, h: f32, p: ThemePalette<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = p.s;
    let (fill, border) = card_surface(p);
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: CONTENT_X * s,
        y: y * s,
        w: CONTENT_W * s,
        h: h * s,
        radius: 12.0 * s,
        fill,
        border,
    });
}

pub fn push_row_divider(y: f32, p: ThemePalette<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = p.s;
    let color = if p.dark {
        [1.0, 1.0, 1.0, 0.075 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.075 * p.alpha]
    };
    cmds.push(OverlayDrawCmd::Line {
        x1: (CONTENT_X + 14.0) * s,
        y1: y * s,
        x2: (CONTENT_X + CONTENT_W - 14.0) * s,
        y2: y * s,
        width: 1.0,
        color,
    });
}

#[allow(clippy::too_many_arguments)]
pub fn push_group_toggle(
    label: String,
    on: bool,
    y: f32,
    row_h: f32,
    action: ControlAction,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    cmds.push(OverlayDrawCmd::Text {
        text: label,
        x: (CONTENT_X + 16.0) * s,
        y: y * s,
        w: (CONTENT_W - 76.0) * s,
        h: row_h * s,
        color: p.fg,
        size_px: 13.0 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });
    let sw_x = CONTENT_X + CONTENT_W - 54.0;
    let sw_y = y + (row_h - 21.0) * 0.5;
    let t = action_toggle_id(&action)
        .and_then(|id| p.toggle_states.and_then(|m| m.get(&id).copied()))
        .unwrap_or(if on { 1.0 } else { 0.0 })
        .clamp(0.0, 1.0);
    let off_col = if p.dark {
        [1.0, 1.0, 1.0, 0.18]
    } else {
        [0.0, 0.0, 0.0, 0.14]
    };
    let track = [
        off_col[0] + (0.04 - off_col[0]) * t,
        off_col[1] + (0.48 - off_col[1]) * t,
        off_col[2] + (1.00 - off_col[2]) * t,
        (off_col[3] + (1.0 - off_col[3]) * t) * p.alpha,
    ];
    let thumb_cx = sw_x + 10.5 + 17.0 * t;
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: sw_x * s,
            y: sw_y * s,
            w: 38.0 * s,
            h: 21.0 * s,
            radius: 10.5 * s,
            fill: track,
            border: [1.0, 1.0, 1.0, 0.08 * p.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: thumb_cx * s,
            cy: (sw_y + 11.7) * s,
            r: 8.8 * s,
            fill: [0.0, 0.0, 0.0, 0.24 * p.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: thumb_cx * s,
            cy: (sw_y + 10.5) * s,
            r: 8.5 * s,
            fill: [1.0, 1.0, 1.0, p.alpha],
        },
    ]);
    hits.push(ControlRegion {
        x: CONTENT_X,
        y,
        w: CONTENT_W,
        h: row_h,
        action,
    });
}

#[allow(clippy::too_many_arguments)]
pub fn push_slider(
    label: String,
    val_txt: String,
    y: f32,
    ratio: f32,
    action: ControlAction,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let pad = 16.0;
    let tx = CONTENT_X + pad;
    let tw = CONTENT_W - pad * 2.0;
    cmds.extend([
        OverlayDrawCmd::Text {
            text: label,
            x: tx * s,
            y: y * s,
            w: (tw - 80.0) * s,
            h: 20.0 * s,
            color: p.fg,
            size_px: 12.8 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: val_txt,
            x: (tx + tw - 80.0) * s,
            y: y * s,
            w: 80.0 * s,
            h: 20.0 * s,
            color: p.sub,
            size_px: 12.2 * s,
            bold: true,
            align: OverlayTextAlign::Right,
        },
    ]);
    let fill_w = (tw * ratio).max(9.0);
    let track_col = if p.dark {
        [1.0, 1.0, 1.0, 0.16 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.11 * p.alpha]
    };
    let thumb_cx = (tx + fill_w).clamp(tx + 9.0, tx + tw - 9.0);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: tx * s,
            y: (y + 26.0) * s,
            w: tw * s,
            h: 4.5 * s,
            radius: 2.25 * s,
            fill: track_col,
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: tx * s,
            y: (y + 26.0) * s,
            w: fill_w * s,
            h: 4.5 * s,
            radius: 2.25 * s,
            fill: [0.04, 0.48, 1.00, p.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: (thumb_cx - 9.0) * s,
            y: (y + 23.2) * s,
            w: 18.0 * s,
            h: 12.5 * s,
            radius: 6.25 * s,
            fill: [0.0, 0.0, 0.0, 0.22 * p.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: (thumb_cx - 9.0) * s,
            y: (y + 22.0) * s,
            w: 18.0 * s,
            h: 12.5 * s,
            radius: 6.25 * s,
            fill: [1.0, 1.0, 1.0, p.alpha],
            border: [0.0, 0.0, 0.0, 0.16 * p.alpha],
        },
    ]);
    hits.push(ControlRegion {
        x: tx,
        y: y + 12.0,
        w: tw,
        h: 30.0,
        action,
    });
}

pub fn push_segmented<T: Clone, F, M>(
    y: f32,
    items: &[(String, T)],
    is_active: F,
    map_action: M,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) where
    F: Fn(&T) -> bool,
    M: Fn(T) -> ControlAction,
{
    let s = p.s;
    let cell_w = CONTENT_W / items.len().max(1) as f32;
    let (bg, bg_b) = card_surface(p);
    let (act_bg, act_b) = if p.dark {
        (
            [1.0, 1.0, 1.0, 0.17 * p.alpha],
            [1.0, 1.0, 1.0, 0.14 * p.alpha],
        )
    } else {
        (
            [1.0, 1.0, 1.0, 0.96 * p.alpha],
            [0.0, 0.0, 0.0, 0.10 * p.alpha],
        )
    };
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: CONTENT_X * s,
        y: y * s,
        w: CONTENT_W * s,
        h: 33.0 * s,
        radius: 9.5 * s,
        fill: bg,
        border: bg_b,
    });
    for (i, (label, val)) in items.iter().enumerate() {
        let cx = CONTENT_X + i as f32 * cell_w;
        let active = is_active(val);
        if active {
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: (cx + 2.5) * s,
                y: (y + 2.5) * s,
                w: (cell_w - 5.0) * s,
                h: 28.0 * s,
                radius: 7.0 * s,
                fill: act_bg,
                border: act_b,
            });
        }
        cmds.push(OverlayDrawCmd::Text {
            text: label.clone(),
            x: cx * s,
            y: y * s,
            w: cell_w * s,
            h: 33.0 * s,
            color: p.fg,
            size_px: 11.8 * s,
            bold: active,
            align: OverlayTextAlign::Center,
        });
        hits.push(ControlRegion {
            x: cx,
            y,
            w: cell_w,
            h: 33.0,
            action: map_action(val.clone()),
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_half_action_button(
    label: String,
    x: f32,
    y: f32,
    w: f32,
    action: ControlAction,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let (fill, border) = card_surface(p);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: 38.0 * s,
            radius: 10.0 * s,
            fill,
            border,
        },
        OverlayDrawCmd::Text {
            text: label,
            x: x * s,
            y: y * s,
            w: w * s,
            h: 38.0 * s,
            color: p.fg,
            size_px: 12.2 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ]);
    hits.push(ControlRegion {
        x,
        y,
        w,
        h: 38.0,
        action,
    });
}
