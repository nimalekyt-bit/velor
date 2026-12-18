use config::ThemeConfig;
use config::schema::AnimationPreset;
use core_types::{DockPosition, LayoutMode};
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

pub const CONTENT_X: f32 = 224.0;
pub const CONTENT_W: f32 = 528.0;

#[derive(Debug, Clone)]
pub enum ControlAction {
    SelectTheme(String),
    SelectWallpaper(String),
    PickCustomWallpaper,
    RestoreOriginalWallpaper,
    SliderIconSize,
    SliderMag,
    SliderSpacing,
    SetLayout(LayoutMode),
    SetPosition(DockPosition),
    SetPreset(AnimationPreset),
    ToggleReplaceTaskbar,
    ToggleSmartAutoHide,
    ToggleScreenshotFriendly,
    ToggleUniformIcons,
    ToggleGameGuard,
    ToggleOledCare,
    ToggleMultiMonitorBars,
    ToggleAllMonitorWindows,
    ImportWindowsPins,
    ExportDiagnosticBundle,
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
    pub fg: [f32; 4],
    pub sub: [f32; 4],
    pub accent: [f32; 4],
    pub alpha: f32,
    pub theme: &'a ThemeConfig,
}

pub fn push_heading(text: String, y: f32, p: ThemePalette<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = p.s;
    cmds.push(OverlayDrawCmd::Text {
        text,
        x: CONTENT_X * s,
        y: y * s,
        w: CONTENT_W * s,
        h: 28.0 * s,
        color: p.fg,
        size_px: 18.0 * s,
        bold: true,
        align: OverlayTextAlign::Left,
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
    cmds.extend([
        OverlayDrawCmd::Text {
            text: label,
            x: CONTENT_X * s,
            y: y * s,
            w: (CONTENT_W - 100.0) * s,
            h: 22.0 * s,
            color: p.fg,
            size_px: 13.0 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: val_txt,
            x: (CONTENT_X + CONTENT_W - 96.0) * s,
            y: y * s,
            w: 96.0 * s,
            h: 22.0 * s,
            color: p.sub,
            size_px: 12.5 * s,
            bold: true,
            align: OverlayTextAlign::Right,
        },
    ]);
    let fill_w = (CONTENT_W * ratio).max(8.0);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: CONTENT_X * s,
            y: (y + 29.0) * s,
            w: CONTENT_W * s,
            h: 6.0 * s,
            radius: 3.0 * s,
            fill: [1.0, 1.0, 1.0, 0.16 * p.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: CONTENT_X * s,
            y: (y + 29.0) * s,
            w: fill_w * s,
            h: 6.0 * s,
            radius: 3.0 * s,
            fill: p.accent,
            border: [0.0; 4],
        },
        OverlayDrawCmd::Circle {
            cx: (CONTENT_X + fill_w) * s,
            cy: (y + 32.0) * s,
            r: 8.5 * s,
            fill: [1.0, 1.0, 1.0, p.alpha],
        },
    ]);
    hits.push(ControlRegion {
        x: CONTENT_X,
        y: y + 16.0,
        w: CONTENT_W,
        h: 32.0,
        action,
    });
}

pub fn push_toggle(
    label: String,
    on: bool,
    y: f32,
    action: ControlAction,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: CONTENT_X * s,
            y: y * s,
            w: CONTENT_W * s,
            h: 46.0 * s,
            radius: 11.0 * s,
            fill: [1.0, 1.0, 1.0, 0.07 * p.alpha],
            border: [1.0, 1.0, 1.0, 0.13 * p.alpha],
        },
        OverlayDrawCmd::Text {
            text: label,
            x: (CONTENT_X + 14.0) * s,
            y: y * s,
            w: (CONTENT_W - 84.0) * s,
            h: 46.0 * s,
            color: p.fg,
            size_px: 13.2 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
    let sw_x = CONTENT_X + CONTENT_W - 58.0;
    let sw_y = y + 11.0;
    let track = if on {
        [0.20, 0.78, 0.44, p.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.20 * p.alpha]
    };
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: sw_x * s,
            y: sw_y * s,
            w: 44.0 * s,
            h: 24.0 * s,
            radius: 12.0 * s,
            fill: track,
            border: [0.0; 4],
        },
        OverlayDrawCmd::Circle {
            cx: (if on { sw_x + 31.0 } else { sw_x + 13.0 }) * s,
            cy: (sw_y + 12.0) * s,
            r: 9.5 * s,
            fill: [1.0, 1.0, 1.0, p.alpha],
        },
    ]);
    hits.push(ControlRegion {
        x: CONTENT_X,
        y,
        w: CONTENT_W,
        h: 46.0,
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
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: CONTENT_X * s,
        y: y * s,
        w: CONTENT_W * s,
        h: 36.0 * s,
        radius: 10.0 * s,
        fill: [1.0, 1.0, 1.0, 0.07 * p.alpha],
        border: [1.0, 1.0, 1.0, 0.13 * p.alpha],
    });
    for (i, (label, val)) in items.iter().enumerate() {
        let cx = CONTENT_X + i as f32 * cell_w;
        let active = is_active(val);
        if active {
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: (cx + 3.0) * s,
                y: (y + 3.0) * s,
                w: (cell_w - 6.0) * s,
                h: 30.0 * s,
                radius: 7.5 * s,
                fill: p.accent,
                border: [0.0; 4],
            });
        }
        cmds.push(OverlayDrawCmd::Text {
            text: label.clone(),
            x: cx * s,
            y: y * s,
            w: cell_w * s,
            h: 36.0 * s,
            color: p.fg,
            size_px: 12.2 * s,
            bold: active,
            align: OverlayTextAlign::Center,
        });
        hits.push(ControlRegion {
            x: cx,
            y,
            w: cell_w,
            h: 36.0,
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
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: 40.0 * s,
            radius: 10.0 * s,
            fill: [p.accent[0], p.accent[1], p.accent[2], 0.24 * p.alpha],
            border: [p.accent[0], p.accent[1], p.accent[2], 0.55 * p.alpha],
        },
        OverlayDrawCmd::Text {
            text: label,
            x: x * s,
            y: y * s,
            w: w * s,
            h: 40.0 * s,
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
        h: 40.0,
        action,
    });
}

fn preview_wallpaper(id: &str, alpha: f32) -> ([f32; 4], [f32; 4]) {
    let (top, bot) = match id {
        "liquid_glass_light" => ([0.38, 0.72, 1.00], [0.82, 0.92, 1.00]),
        "frosted_glass" => ([0.26, 0.39, 0.56], [0.10, 0.16, 0.25]),
        "mica_clean" => ([0.14, 0.36, 0.72], [0.06, 0.12, 0.26]),
        "hypr_minimal" => ([0.18, 0.20, 0.25], [0.07, 0.08, 0.11]),
        "oled_stealth" => ([0.07, 0.07, 0.10], [0.01, 0.01, 0.02]),
        "aura_glow" => ([0.44, 0.16, 0.68], [0.08, 0.10, 0.28]),
        _ => ([0.10, 0.44, 0.90], [0.04, 0.11, 0.24]),
    };
    (
        [top[0], top[1], top[2], alpha],
        [bot[0], bot[1], bot[2], alpha],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn push_theme_preview_card(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    id: &str,
    t: &ThemeConfig,
    active: bool,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let border = if active {
        [p.accent[0], p.accent[1], p.accent[2], 0.92 * p.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.14 * p.alpha]
    };
    let fill = [1.0, 1.0, 1.0, if active { 0.14 } else { 0.055 } * p.alpha];
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: x * s,
        y: y * s,
        w: w * s,
        h: h * s,
        radius: 13.0 * s,
        fill,
        border,
    });
    let (top, bot) = preview_wallpaper(id, p.alpha);
    let px = x + 10.0;
    let py = y + 12.0;
    cmds.extend([
        OverlayDrawCmd::GradientPill {
            x: px * s,
            y: py * s,
            w: 84.0 * s,
            h: 60.0 * s,
            radius: 9.0 * s,
            top,
            bottom: bot,
            border: [1.0, 1.0, 1.0, 0.22 * p.alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: (px + 8.0) * s,
            y: (py + 39.0) * s,
            w: 68.0 * s,
            h: 15.0 * s,
            radius: 6.0 * s,
            fill: [
                t.tint_color[0],
                t.tint_color[1],
                t.tint_color[2],
                0.88 * p.alpha,
            ],
            border: [
                t.rim_color[0],
                t.rim_color[1],
                t.rim_color[2],
                0.78 * p.alpha,
            ],
        },
    ]);
    let dots = [
        [0.98, 0.40, 0.36, p.alpha],
        [
            t.accent_color[0],
            t.accent_color[1],
            t.accent_color[2],
            p.alpha,
        ],
        [0.96, 0.78, 0.24, p.alpha],
        [0.32, 0.84, 0.48, p.alpha],
    ];
    for (idx, col) in dots.iter().enumerate() {
        cmds.push(OverlayDrawCmd::Circle {
            cx: (px + 20.0 + idx as f32 * 14.5) * s,
            cy: (py + 46.5) * s,
            r: 4.0 * s,
            fill: *col,
        });
    }
    cmds.push(OverlayDrawCmd::Text {
        text: t.name.clone(),
        x: (x + 106.0) * s,
        y: (y + 22.0) * s,
        w: (w - 116.0) * s,
        h: 40.0 * s,
        color: p.fg,
        size_px: 13.0 * s,
        bold: active,
        align: OverlayTextAlign::Left,
    });
}
