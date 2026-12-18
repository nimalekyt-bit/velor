use render_engine::{OverlayDrawCmd, OverlayTextAlign};

pub fn push_velor_logo(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::Line {
            x1: cx - 5.2 * s,
            y1: cy - 4.4 * s,
            x2: cx - 0.4 * s,
            y2: cy + 4.4 * s,
            width: 2.15 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx + 5.2 * s,
            y1: cy - 4.4 * s,
            x2: cx + 0.4 * s,
            y2: cy + 4.4 * s,
            width: 2.15 * s,
            color: fg,
        },
        OverlayDrawCmd::Circle {
            cx,
            cy: cy - 4.8 * s,
            r: 1.3 * s,
            fill: fg,
        },
    ]);
}

pub fn push_wifi_icon(
    cx: f32,
    cy: f32,
    s: f32,
    connected: bool,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let col = if connected {
        fg
    } else {
        [fg[0], fg[1], fg[2], fg[3] * 0.35]
    };
    let origin_y = cy + 4.2 * s;
    for r in [8.4_f32, 5.5, 2.7] {
        cmds.push(OverlayDrawCmd::Arc {
            cx,
            cy: origin_y,
            r: r * s,
            start_deg: -134.0,
            sweep_deg: 88.0,
            width: 1.45 * s,
            color: col,
        });
    }
    cmds.push(OverlayDrawCmd::Circle {
        cx,
        cy: origin_y,
        r: 1.25 * s,
        fill: col,
    });
    if !connected {
        cmds.push(OverlayDrawCmd::Line {
            x1: cx - 5.5 * s,
            y1: cy + 4.5 * s,
            x2: cx + 5.5 * s,
            y2: cy - 4.5 * s,
            width: 1.45 * s,
            color: [0.96, 0.34, 0.34, fg[3]],
        });
    }
}

pub fn push_speaker_icon(
    cx: f32,
    cy: f32,
    s: f32,
    volume: f32,
    muted: bool,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: cx - 6.0 * s,
            y: cy - 2.2 * s,
            w: 3.4 * s,
            h: 4.4 * s,
            radius: 1.0 * s,
            fill: fg,
            border: [0.0; 4],
        },
        OverlayDrawCmd::Line {
            x1: cx - 3.0 * s,
            y1: cy - 1.8 * s,
            x2: cx - 0.5 * s,
            y2: cy - 4.2 * s,
            width: 1.8 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx - 3.0 * s,
            y1: cy + 1.8 * s,
            x2: cx - 0.5 * s,
            y2: cy + 4.2 * s,
            width: 1.8 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx - 0.5 * s,
            y1: cy - 4.2 * s,
            x2: cx - 0.5 * s,
            y2: cy + 4.2 * s,
            width: 1.8 * s,
            color: fg,
        },
    ]);
    if muted || volume < 0.02 {
        cmds.push(OverlayDrawCmd::Line {
            x1: cx + 2.2 * s,
            y1: cy - 3.2 * s,
            x2: cx + 6.8 * s,
            y2: cy + 3.2 * s,
            width: 1.5 * s,
            color: [0.96, 0.36, 0.36, fg[3]],
        });
    } else {
        let waves = if volume > 0.65 {
            3
        } else if volume > 0.25 {
            2
        } else {
            1
        };
        for i in 0..waves {
            let r = (3.0 + i as f32 * 2.2) * s;
            cmds.push(OverlayDrawCmd::Arc {
                cx: cx - 0.4 * s,
                cy,
                r,
                start_deg: -42.0,
                sweep_deg: 84.0,
                width: 1.35 * s,
                color: fg,
            });
        }
    }
}

pub fn push_search_icon(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::StrokeCircle {
            cx: cx - 1.2 * s,
            cy: cy - 1.2 * s,
            r: 4.3 * s,
            width: 1.55 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx + 2.0 * s,
            y1: cy + 2.0 * s,
            x2: cx + 5.6 * s,
            y2: cy + 5.6 * s,
            width: 1.75 * s,
            color: fg,
        },
    ]);
}

pub fn push_cc_icon(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: cx - 6.8 * s,
            y: cy - 4.8 * s,
            w: 13.6 * s,
            h: 4.2 * s,
            radius: 2.1 * s,
            fill: [fg[0], fg[1], fg[2], fg[3] * 0.22],
            border: [fg[0], fg[1], fg[2], fg[3] * 0.72],
        },
        OverlayDrawCmd::Circle {
            cx: cx - 4.4 * s,
            cy: cy - 2.7 * s,
            r: 1.65 * s,
            fill: fg,
        },
        OverlayDrawCmd::RoundedPill {
            x: cx - 6.8 * s,
            y: cy + 0.8 * s,
            w: 13.6 * s,
            h: 4.2 * s,
            radius: 2.1 * s,
            fill: [fg[0], fg[1], fg[2], fg[3] * 0.22],
            border: [fg[0], fg[1], fg[2], fg[3] * 0.72],
        },
        OverlayDrawCmd::Circle {
            cx: cx + 4.4 * s,
            cy: cy + 2.9 * s,
            r: 1.65 * s,
            fill: fg,
        },
    ]);
}

pub fn push_battery_icon(
    x: f32,
    cy: f32,
    s: f32,
    pct: u8,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let bx = x + 32.0 * s;
    let bw = 20.0 * s;
    let bh = 10.5 * s;
    let by = cy - bh * 0.5;
    let fill_col = if pct <= 20 {
        [0.98, 0.30, 0.28, fg[3]]
    } else if pct <= 40 {
        [0.98, 0.76, 0.22, fg[3]]
    } else {
        [0.24, 0.84, 0.44, fg[3]]
    };
    let fill_w = ((bw - 3.5 * s) * (pct as f32 / 100.0).clamp(0.12, 1.0)).max(2.5 * s);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: format!("{pct}%"),
            x,
            y: cy - 10.0 * s,
            w: 30.0 * s,
            h: 20.0 * s,
            color: fg,
            size_px: 11.2 * s,
            bold: false,
            align: OverlayTextAlign::Right,
        },
        OverlayDrawCmd::RoundedPill {
            x: bx,
            y: by,
            w: bw,
            h: bh,
            radius: 3.0 * s,
            fill: [0.0; 4],
            border: [fg[0], fg[1], fg[2], fg[3] * 0.75],
        },
        OverlayDrawCmd::RoundedPill {
            x: bx + 1.8 * s,
            y: by + 1.8 * s,
            w: fill_w,
            h: bh - 3.6 * s,
            radius: 1.5 * s,
            fill: fill_col,
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: bx + bw + 0.5 * s,
            y: cy - 2.2 * s,
            w: 1.8 * s,
            h: 4.4 * s,
            radius: 0.9 * s,
            fill: [fg[0], fg[1], fg[2], fg[3] * 0.75],
            border: [0.0; 4],
        },
    ]);
}

pub fn push_sidebar_badge(
    x: f32,
    y: f32,
    s: f32,
    tab_idx: usize,
    alpha: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let (top, bot, glyph) = match tab_idx {
        0 => ([0.95, 0.36, 0.68, alpha], [0.58, 0.28, 0.92, alpha], "✦"),
        1 => ([0.16, 0.72, 0.90, alpha], [0.18, 0.42, 0.94, alpha], "◐"),
        2 => ([0.22, 0.62, 1.00, alpha], [0.10, 0.38, 0.88, alpha], "▣"),
        3 => ([1.00, 0.62, 0.20, alpha], [0.92, 0.34, 0.16, alpha], "◈"),
        _ => ([0.26, 0.78, 0.52, alpha], [0.14, 0.52, 0.38, alpha], "⚙"),
    };
    cmds.extend([
        OverlayDrawCmd::GradientPill {
            x: x * s,
            y: y * s,
            w: 22.0 * s,
            h: 22.0 * s,
            radius: 6.0 * s,
            top,
            bottom: bot,
            border: [1.0, 1.0, 1.0, 0.28 * alpha],
        },
        OverlayDrawCmd::Text {
            text: glyph.to_owned(),
            x: x * s,
            y: (y - 0.5) * s,
            w: 22.0 * s,
            h: 22.0 * s,
            color: [1.0, 1.0, 1.0, alpha],
            size_px: 12.5 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ]);
}

pub fn push_traffic_lights(s: f32, alpha: f32, hovered: bool, cmds: &mut Vec<OverlayDrawCmd>) {
    let specs = [
        (24.0_f32, [1.00, 0.37, 0.34, alpha], "×"),
        (44.0, [1.00, 0.74, 0.18, alpha], "−"),
        (64.0, [0.16, 0.79, 0.25, alpha], "+"),
    ];
    for (cx, fill, sym) in specs {
        cmds.push(OverlayDrawCmd::Circle {
            cx: cx * s,
            cy: 23.0 * s,
            r: 6.3 * s,
            fill,
        });
        if hovered {
            cmds.push(OverlayDrawCmd::Text {
                text: sym.to_owned(),
                x: (cx - 6.0) * s,
                y: 16.5 * s,
                w: 12.0 * s,
                h: 12.0 * s,
                color: [0.12, 0.08, 0.06, 0.85 * alpha],
                size_px: 10.5 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_badge_tile(
    cmds: &mut Vec<OverlayDrawCmd>,
    s: f32,
    r: [f32; 4],
    active: bool,
    card: [f32; 4],
    border: [f32; 4],
    ac: [f32; 4],
    fg: [f32; 4],
    sub: [f32; 4],
    title: String,
    subtitle: String,
) {
    let badge_fill = if active {
        ac
    } else {
        [1.0, 1.0, 1.0, 0.15 * fg[3]]
    };
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: r[0] * s,
            y: r[1] * s,
            w: r[2] * s,
            h: r[3] * s,
            radius: 13.0 * s,
            fill: card,
            border,
        },
        OverlayDrawCmd::Circle {
            cx: (r[0] + 18.0) * s,
            cy: (r[1] + r[3] * 0.5) * s,
            r: 12.5 * s,
            fill: badge_fill,
        },
        OverlayDrawCmd::Text {
            text: title,
            x: (r[0] + 36.0) * s,
            y: (r[1] + 7.0) * s,
            w: (r[2] - 42.0) * s,
            h: 18.0 * s,
            color: fg,
            size_px: 12.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: subtitle,
            x: (r[0] + 36.0) * s,
            y: (r[1] + 25.0) * s,
            w: (r[2] - 42.0) * s,
            h: 16.0 * s,
            color: sub,
            size_px: 11.0 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
}

pub fn push_tray_chevron_icon(
    cx: f32,
    cy: f32,
    s: f32,
    color: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.extend([
        OverlayDrawCmd::Line {
            x1: cx - 4.2 * s,
            y1: cy + 1.8 * s,
            x2: cx,
            y2: cy - 2.4 * s,
            width: 1.7 * s,
            color,
        },
        OverlayDrawCmd::Line {
            x1: cx,
            y1: cy - 2.4 * s,
            x2: cx + 4.2 * s,
            y2: cy + 1.8 * s,
            width: 1.7 * s,
            color,
        },
    ]);
}
