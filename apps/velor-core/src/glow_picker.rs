use config::schema::GlowColorMode;
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::glow_style::GLOW_SWATCHES;
use crate::settings_controls::{CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette};
use crate::state::VelorAppState;

pub const PICKER_X: f32 = CONTENT_X + 14.0;
pub const PICKER_W: f32 = 240.0;

#[must_use]
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let i = h.floor() as i32;
    let f = h - h.floor();
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match i.rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

#[must_use]
pub fn rgb_to_hsv(rgb: [f32; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (
        rgb[0].clamp(0.0, 1.0),
        rgb[1].clamp(0.0, 1.0),
        rgb[2].clamp(0.0, 1.0),
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-5 {
        0.0
    } else if (max - r).abs() < 1e-5 {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if (max - g).abs() < 1e-5 {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max < 1e-5 { 0.0 } else { d / max };
    (h, s, max)
}

#[must_use]
pub fn rgb_hex(rgb: [f32; 3]) -> String {
    let r = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn push_hue_bar(
    hue: f32,
    y: f32,
    i18n: &I18nService,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let bar_y = y + 16.0;
    let bar_h = 11.0;
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("settings-glow-hue"),
        x: PICKER_X * s,
        y: (y - 1.0) * s,
        w: 140.0 * s,
        h: 15.0 * s,
        color: p.sub,
        size_px: 10.6 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });
    cmds.push(OverlayDrawCmd::Text {
        text: format!("{:.0}°", hue.rem_euclid(1.0) * 360.0),
        x: (PICKER_X + PICKER_W - 44.0) * s,
        y: (y - 1.0) * s,
        w: 44.0 * s,
        h: 15.0 * s,
        color: p.fg,
        size_px: 10.4 * s,
        bold: true,
        align: OverlayTextAlign::Right,
    });
    cmds.push(OverlayDrawCmd::PushClipRounded {
        x: PICKER_X * s,
        y: bar_y * s,
        w: PICKER_W * s,
        h: bar_h * s,
        radius: 5.5 * s,
    });
    let segs = 24usize;
    let sw = PICKER_W / segs as f32;
    for i in 0..segs {
        let c = hsv_to_rgb(i as f32 / segs as f32, 0.92, 1.0);
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: (PICKER_X + i as f32 * sw - 0.3) * s,
            y: bar_y * s,
            w: (sw + 0.8) * s,
            h: bar_h * s,
            radius: 0.0,
            fill: [c[0], c[1], c[2], p.alpha],
            border: [0.0; 4],
        });
    }
    cmds.push(OverlayDrawCmd::PopClip);
    let tx = (PICKER_X + hue.clamp(0.0, 1.0) * PICKER_W)
        .clamp(PICKER_X + 6.0, PICKER_X + PICKER_W - 6.0);
    let picked = hsv_to_rgb(hue, 0.95, 1.0);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: PICKER_X * s,
            y: bar_y * s,
            w: PICKER_W * s,
            h: bar_h * s,
            radius: 5.5 * s,
            fill: [0.0; 4],
            border: [1.0, 1.0, 1.0, 0.25 * p.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: tx * s,
            cy: (bar_y + bar_h * 0.5 + 0.8) * s,
            r: 7.4 * s,
            fill: [0.0, 0.0, 0.0, 0.30 * p.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: tx * s,
            cy: (bar_y + bar_h * 0.5) * s,
            r: 7.0 * s,
            fill: [1.0, 1.0, 1.0, p.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: tx * s,
            cy: (bar_y + bar_h * 0.5) * s,
            r: 4.5 * s,
            fill: [picked[0], picked[1], picked[2], p.alpha],
        },
    ]);
    hits.push(ControlRegion {
        x: PICKER_X,
        y: bar_y - 5.0,
        w: PICKER_W,
        h: bar_h + 10.0,
        action: ControlAction::SliderGlowHue,
    });
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn push_sat_bar(
    hue: f32,
    sat: f32,
    y: f32,
    i18n: &I18nService,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let bar_y = y + 16.0;
    let bar_h = 11.0;
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("settings-glow-sat"),
        x: PICKER_X * s,
        y: (y - 1.0) * s,
        w: 140.0 * s,
        h: 15.0 * s,
        color: p.sub,
        size_px: 10.6 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });
    cmds.push(OverlayDrawCmd::Text {
        text: format!("{:.0}%", sat.clamp(0.0, 1.0) * 100.0),
        x: (PICKER_X + PICKER_W - 44.0) * s,
        y: (y - 1.0) * s,
        w: 44.0 * s,
        h: 15.0 * s,
        color: p.fg,
        size_px: 10.4 * s,
        bold: true,
        align: OverlayTextAlign::Right,
    });
    cmds.push(OverlayDrawCmd::PushClipRounded {
        x: PICKER_X * s,
        y: bar_y * s,
        w: PICKER_W * s,
        h: bar_h * s,
        radius: 5.5 * s,
    });
    let segs = 16usize;
    let sw = PICKER_W / segs as f32;
    for i in 0..segs {
        let c = hsv_to_rgb(hue, i as f32 / (segs - 1) as f32, 1.0);
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: (PICKER_X + i as f32 * sw - 0.3) * s,
            y: bar_y * s,
            w: (sw + 0.8) * s,
            h: bar_h * s,
            radius: 0.0,
            fill: [c[0], c[1], c[2], p.alpha],
            border: [0.0; 4],
        });
    }
    cmds.push(OverlayDrawCmd::PopClip);
    let tx = (PICKER_X + sat.clamp(0.0, 1.0) * PICKER_W)
        .clamp(PICKER_X + 6.0, PICKER_X + PICKER_W - 6.0);
    let cur = hsv_to_rgb(hue, sat, 1.0);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: PICKER_X * s,
            y: bar_y * s,
            w: PICKER_W * s,
            h: bar_h * s,
            radius: 5.5 * s,
            fill: [0.0; 4],
            border: [1.0, 1.0, 1.0, 0.25 * p.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: tx * s,
            cy: (bar_y + bar_h * 0.5 + 0.8) * s,
            r: 7.4 * s,
            fill: [0.0, 0.0, 0.0, 0.30 * p.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: tx * s,
            cy: (bar_y + bar_h * 0.5) * s,
            r: 7.0 * s,
            fill: [1.0, 1.0, 1.0, p.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: tx * s,
            cy: (bar_y + bar_h * 0.5) * s,
            r: 4.5 * s,
            fill: [cur[0], cur[1], cur[2], p.alpha],
        },
    ]);
    hits.push(ControlRegion {
        x: PICKER_X,
        y: bar_y - 5.0,
        w: PICKER_W,
        h: bar_h + 10.0,
        action: ControlAction::SliderGlowSat,
    });
}

#[allow(clippy::too_many_lines)]
pub fn push_live_swatch_and_dots(
    y: f32,
    guard: &VelorAppState,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let rgb = guard.config.glow_custom_color;
    let rx = CONTENT_X + 272.0;
    let rw = CONTENT_W - 286.0;
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: rx * s,
            y: y * s,
            w: 32.0 * s,
            h: 32.0 * s,
            radius: 9.0 * s,
            fill: [rgb[0], rgb[1], rgb[2], p.alpha],
            border: [1.0, 1.0, 1.0, 0.45 * p.alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: rx * s,
            y: y * s,
            w: 32.0 * s,
            h: 14.0 * s,
            radius: 7.0 * s,
            fill: [1.0, 1.0, 1.0, 0.18 * p.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::Text {
            text: rgb_hex(rgb),
            x: (rx + 40.0) * s,
            y: (y + 1.0) * s,
            w: (rw - 40.0) * s,
            h: 18.0 * s,
            color: p.fg,
            size_px: 12.6 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: if guard.config.glow_color_mode == GlowColorMode::Custom {
                "RGB Custom"
            } else {
                "Click to pick"
            }
            .to_owned(),
            x: (rx + 40.0) * s,
            y: (y + 17.0) * s,
            w: (rw - 40.0) * s,
            h: 14.0 * s,
            color: p.sub,
            size_px: 10.2 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
    let dot_y = y + 51.0;
    let step = (rw - 24.0) / 5.0;
    for (idx, &dot) in GLOW_SWATCHES.iter().take(6).enumerate() {
        let cx = rx + 12.0 + idx as f32 * step;
        let sel = guard.config.glow_color_mode == GlowColorMode::Custom
            && (rgb[0] - dot[0]).abs() < 0.03
            && (rgb[1] - dot[1]).abs() < 0.03
            && (rgb[2] - dot[2]).abs() < 0.03;
        cmds.push(OverlayDrawCmd::Circle {
            cx: cx * s,
            cy: dot_y * s,
            r: if sel { 10.5 } else { 8.5 } * s,
            fill: [dot[0], dot[1], dot[2], p.alpha],
        });
        if sel {
            cmds.push(OverlayDrawCmd::StrokeCircle {
                cx: cx * s,
                cy: dot_y * s,
                r: 12.0 * s,
                width: 1.8 * s,
                color: [1.0, 1.0, 1.0, 0.92 * p.alpha],
            });
        }
        hits.push(ControlRegion {
            x: cx - 12.0,
            y: dot_y - 12.0,
            w: 24.0,
            h: 24.0,
            action: ControlAction::SetGlowCustomColor(dot),
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_half_slider(
    label: String,
    val_txt: String,
    x: f32,
    y: f32,
    w: f32,
    ratio: f32,
    action: ControlAction,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let fill_w = (w * ratio.clamp(0.0, 1.0)).max(9.0);
    let track = if p.dark {
        [1.0, 1.0, 1.0, 0.16 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.11 * p.alpha]
    };
    let thumb_cx = (x + fill_w).clamp(x + 8.0, x + w - 8.0);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: label,
            x: x * s,
            y: y * s,
            w: (w - 48.0) * s,
            h: 16.0 * s,
            color: p.fg,
            size_px: 11.4 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: val_txt,
            x: (x + w - 48.0) * s,
            y: y * s,
            w: 48.0 * s,
            h: 16.0 * s,
            color: p.sub,
            size_px: 11.0 * s,
            bold: true,
            align: OverlayTextAlign::Right,
        },
        OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: (y + 22.0) * s,
            w: w * s,
            h: 4.5 * s,
            radius: 2.25 * s,
            fill: track,
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: (y + 22.0) * s,
            w: fill_w * s,
            h: 4.5 * s,
            radius: 2.25 * s,
            fill: [0.04, 0.48, 1.00, p.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: (thumb_cx - 8.0) * s,
            y: (y + 19.0) * s,
            w: 16.0 * s,
            h: 11.5 * s,
            radius: 5.75 * s,
            fill: [0.0, 0.0, 0.0, 0.22 * p.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: (thumb_cx - 8.0) * s,
            y: (y + 18.0) * s,
            w: 16.0 * s,
            h: 11.5 * s,
            radius: 5.75 * s,
            fill: [1.0, 1.0, 1.0, p.alpha],
            border: [0.0, 0.0, 0.0, 0.16 * p.alpha],
        },
    ]);
    hits.push(ControlRegion {
        x,
        y: y + 10.0,
        w,
        h: 26.0,
        action,
    });
}
