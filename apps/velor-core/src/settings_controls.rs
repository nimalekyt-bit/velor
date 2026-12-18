use config::ThemeConfig;
use config::schema::{AnimationPreset, GlowColorMode, GlowEffect};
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
    SetGlowEffect(GlowEffect),
    SetGlowColorMode(GlowColorMode),
    SetGlowCustomColor([f32; 3]),
    SliderGlowIntensity,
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
    pub dark: bool,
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

fn card_surface(p: ThemePalette<'_>) -> ([f32; 4], [f32; 4]) {
    if p.dark {
        (
            [1.0, 1.0, 1.0, 0.065 * p.alpha],
            [1.0, 1.0, 1.0, 0.10 * p.alpha],
        )
    } else {
        (
            [1.0, 1.0, 1.0, 0.86 * p.alpha],
            [0.0, 0.0, 0.0, 0.08 * p.alpha],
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
    let track = if on {
        [0.04, 0.48, 1.00, p.alpha]
    } else if p.dark {
        [1.0, 1.0, 1.0, 0.18 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.14 * p.alpha]
    };
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: sw_x * s,
            y: sw_y * s,
            w: 38.0 * s,
            h: 21.0 * s,
            radius: 10.5 * s,
            fill: track,
            border: [0.0; 4],
        },
        OverlayDrawCmd::Circle {
            cx: (if on { sw_x + 27.5 } else { sw_x + 10.5 }) * s,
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

fn preview_wallpaper(id: &str, alpha: f32) -> ([f32; 4], [f32; 4]) {
    let (top, bot) = match id {
        "liquid_glass_light" => ([0.38, 0.72, 1.00], [0.82, 0.92, 1.00]),
        "macos_frosted" => ([0.24, 0.42, 0.64], [0.09, 0.16, 0.28]),
        "windows_mica_clean" => ([0.14, 0.36, 0.72], [0.06, 0.12, 0.26]),
        "hypr_minimal" => ([0.18, 0.20, 0.25], [0.07, 0.08, 0.11]),
        "oled_stealth" => ([0.06, 0.06, 0.09], [0.01, 0.01, 0.02]),
        "aura_glow" => ([0.48, 0.16, 0.74], [0.08, 0.10, 0.28]),
        "sunset_amber" => ([0.78, 0.36, 0.14], [0.18, 0.07, 0.06]),
        "emerald_aurora" => ([0.08, 0.56, 0.48], [0.03, 0.12, 0.16]),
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
    id: &str,
    t: &ThemeConfig,
    active: bool,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let th = 74.0;
    let (top, bot) = preview_wallpaper(id, p.alpha);
    let ring = if active {
        [p.accent[0], p.accent[1], p.accent[2], p.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.16 * p.alpha]
    };
    cmds.push(OverlayDrawCmd::GradientPill {
        x: x * s,
        y: y * s,
        w: w * s,
        h: th * s,
        radius: 10.0 * s,
        top,
        bottom: bot,
        border: ring,
    });
    push_mini_desktop_chrome(x, y, w, th, t, p, cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: t.name.clone(),
        x: x * s,
        y: (y + th + 4.0) * s,
        w: w * s,
        h: 20.0 * s,
        color: if active { p.fg } else { p.sub },
        size_px: 11.5 * s,
        bold: active,
        align: OverlayTextAlign::Center,
    });
}

fn with_a(c: [f32; 4], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

fn push_mini_desktop_chrome(
    x: f32,
    y: f32,
    w: f32,
    th: f32,
    t: &ThemeConfig,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let luma = 0.2126 * t.tint_color[0] + 0.7152 * t.tint_color[1] + 0.0722 * t.tint_color[2];
    let win_bg = if luma >= 0.46 {
        [0.95, 0.96, 0.99, 0.88 * p.alpha]
    } else {
        [0.10, 0.12, 0.17, 0.88 * p.alpha]
    };
    let rim_border = with_a(t.rim_color, 0.45 * p.alpha);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: (x + 2.0) * s,
            y: (y + 2.0) * s,
            w: (w - 4.0) * s,
            h: 6.5 * s,
            radius: 3.0 * s,
            fill: with_a(t.tint_color, 0.72 * p.alpha),
            border: rim_border,
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + 22.0) * s,
            y: (y + 15.0) * s,
            w: (w - 44.0) * s,
            h: 40.0 * s,
            radius: 5.5 * s,
            fill: win_bg,
            border: [1.0, 1.0, 1.0, 0.22 * p.alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + w * 0.5 - 32.0) * s,
            y: (y + th - 11.0) * s,
            w: 64.0 * s,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: with_a(t.tint_color, 0.78 * p.alpha),
            border: rim_border,
        },
    ]);
    for (idx, col) in [
        [1.0, 0.38, 0.34, p.alpha],
        [1.0, 0.74, 0.20, p.alpha],
        [0.18, 0.78, 0.26, p.alpha],
    ]
    .iter()
    .enumerate()
    {
        cmds.push(OverlayDrawCmd::Circle {
            cx: (x + 29.0 + idx as f32 * 5.5) * s,
            cy: (y + 21.0) * s,
            r: 1.8 * s,
            fill: *col,
        });
    }
}
