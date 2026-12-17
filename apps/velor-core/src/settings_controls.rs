use config::ThemeConfig;
use config::schema::AnimationPreset;
use core_types::{DockPosition, LayoutMode};
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

#[derive(Debug, Clone)]
pub enum ControlAction {
    SelectTheme(String),
    SliderIconSize,
    SliderMag,
    SliderSpacing,
    SetLayout(LayoutMode),
    SetPosition(DockPosition),
    SetPreset(AnimationPreset),
    ToggleReplaceTaskbar,
    ToggleScreenshotFriendly,
    ToggleGameGuard,
    ToggleOledCare,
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
        x: 218.0 * s,
        y: y * s,
        w: 490.0 * s,
        h: 28.0 * s,
        color: p.fg,
        size_px: 17.5 * s,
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
    let x = 218.0;
    let w = 492.0;
    cmds.push(OverlayDrawCmd::Text {
        text: label,
        x: x * s,
        y: y * s,
        w: 360.0 * s,
        h: 22.0 * s,
        color: p.fg,
        size_px: 13.0 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });
    cmds.push(OverlayDrawCmd::Text {
        text: val_txt,
        x: (x + w - 90.0) * s,
        y: y * s,
        w: 90.0 * s,
        h: 22.0 * s,
        color: p.sub,
        size_px: 12.5 * s,
        bold: true,
        align: OverlayTextAlign::Right,
    });
    let fill_w = (w * ratio).max(8.0);
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: x * s,
        y: (y + 30.0) * s,
        w: w * s,
        h: 6.0 * s,
        radius: 3.0 * s,
        fill: [1.0, 1.0, 1.0, 0.18 * p.alpha],
        border: [0.0; 4],
    });
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: x * s,
        y: (y + 30.0) * s,
        w: fill_w * s,
        h: 6.0 * s,
        radius: 3.0 * s,
        fill: p.accent,
        border: [0.0; 4],
    });
    cmds.push(OverlayDrawCmd::Circle {
        cx: (x + fill_w) * s,
        cy: (y + 33.0) * s,
        r: 8.5 * s,
        fill: [1.0, 1.0, 1.0, p.alpha],
    });
    hits.push(ControlRegion {
        x,
        y: y + 18.0,
        w,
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
    let x = 218.0;
    let w = 492.0;
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: x * s,
        y: y * s,
        w: w * s,
        h: 48.0 * s,
        radius: 11.0 * s,
        fill: [1.0, 1.0, 1.0, 0.08 * p.alpha],
        border: [1.0, 1.0, 1.0, 0.14 * p.alpha],
    });
    cmds.push(OverlayDrawCmd::Text {
        text: label,
        x: (x + 14.0) * s,
        y: y * s,
        w: 390.0 * s,
        h: 48.0 * s,
        color: p.fg,
        size_px: 13.5 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });
    let sw_x = x + w - 58.0;
    let sw_y = y + 12.0;
    let track = if on {
        [0.20, 0.78, 0.42, p.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.22 * p.alpha]
    };
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: sw_x * s,
        y: sw_y * s,
        w: 44.0 * s,
        h: 24.0 * s,
        radius: 12.0 * s,
        fill: track,
        border: [0.0; 4],
    });
    let knob_x = if on { sw_x + 31.0 } else { sw_x + 13.0 };
    cmds.push(OverlayDrawCmd::Circle {
        cx: knob_x * s,
        cy: (sw_y + 12.0) * s,
        r: 9.5 * s,
        fill: [1.0, 1.0, 1.0, p.alpha],
    });
    hits.push(ControlRegion {
        x,
        y,
        w,
        h: 48.0,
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
    let total_w = 492.0;
    let cell_w = total_w / items.len().max(1) as f32;
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: 218.0 * s,
        y: y * s,
        w: total_w * s,
        h: 38.0 * s,
        radius: 10.0 * s,
        fill: [1.0, 1.0, 1.0, 0.08 * p.alpha],
        border: [1.0, 1.0, 1.0, 0.14 * p.alpha],
    });
    for (i, (label, val)) in items.iter().enumerate() {
        let cx = 218.0 + i as f32 * cell_w;
        let active = is_active(val);
        if active {
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: (cx + 3.0) * s,
                y: (y + 3.0) * s,
                w: (cell_w - 6.0) * s,
                h: 32.0 * s,
                radius: 8.0 * s,
                fill: p.accent,
                border: [0.0; 4],
            });
        }
        cmds.push(OverlayDrawCmd::Text {
            text: label.clone(),
            x: cx * s,
            y: y * s,
            w: cell_w * s,
            h: 38.0 * s,
            color: p.fg,
            size_px: 12.0 * s,
            bold: active,
            align: OverlayTextAlign::Center,
        });
        hits.push(ControlRegion {
            x: cx,
            y,
            w: cell_w,
            h: 38.0,
            action: map_action(val.clone()),
        });
    }
}
