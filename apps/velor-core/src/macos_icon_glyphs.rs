use render_engine::{OverlayDrawCmd, OverlayTextAlign};

fn ln(x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: [f32; 4]) -> OverlayDrawCmd {
    OverlayDrawCmd::Line {
        x1,
        y1,
        x2,
        y2,
        width,
        color,
    }
}

#[allow(clippy::too_many_lines)]
pub fn push_sidebar_badge(
    x: f32,
    y: f32,
    s: f32,
    tab_idx: usize,
    alpha: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let (top, bot) = match tab_idx {
        0 => ([0.96, 0.36, 0.72, alpha], [0.46, 0.24, 0.94, alpha]),
        1 => ([0.14, 0.78, 0.96, alpha], [0.16, 0.38, 0.94, alpha]),
        2 => ([0.20, 0.64, 1.00, alpha], [0.08, 0.34, 0.88, alpha]),
        3 => ([1.00, 0.66, 0.18, alpha], [0.94, 0.30, 0.14, alpha]),
        _ => ([0.22, 0.82, 0.56, alpha], [0.10, 0.50, 0.38, alpha]),
    };
    cmds.extend([
        OverlayDrawCmd::GradientPill {
            x: x * s,
            y: y * s,
            w: 22.0 * s,
            h: 22.0 * s,
            radius: 6.2 * s,
            top,
            bottom: bot,
            border: [1.0, 1.0, 1.0, 0.42 * alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + 1.0) * s,
            y: (y + 1.0) * s,
            w: 20.0 * s,
            h: 9.0 * s,
            radius: 4.5 * s,
            fill: [1.0, 1.0, 1.0, 0.14 * alpha],
            border: [0.0; 4],
        },
    ]);
    let (cx, cy, fg) = ((x + 11.0) * s, (y + 11.0) * s, [1.0, 1.0, 1.0, alpha]);
    match tab_idx {
        0 => cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: cx - 5.2 * s,
                y: cy - 3.6 * s,
                w: 7.4 * s,
                h: 7.4 * s,
                radius: 2.2 * s,
                fill: [1.0, 1.0, 1.0, 0.35 * alpha],
                border: [1.0, 1.0, 1.0, 0.88 * alpha],
            },
            OverlayDrawCmd::RoundedPill {
                x: cx - 2.0 * s,
                y: cy - 2.2 * s,
                w: 7.4 * s,
                h: 7.4 * s,
                radius: 2.2 * s,
                fill: [1.0, 1.0, 1.0, 0.78 * alpha],
                border: fg,
            },
            OverlayDrawCmd::Circle {
                cx: cx + 4.4 * s,
                cy: cy - 4.4 * s,
                r: 1.5 * s,
                fill: fg,
            },
        ]),
        1 => push_desktop_clean_icon(cx, cy, s * 0.72, fg, cmds),
        2 => push_dock_bar_icon(cx, cy, s * 0.74, fg, cmds),
        3 => cmds.extend([
            OverlayDrawCmd::Arc {
                cx: cx - 0.2 * s,
                cy: cy + 0.5 * s,
                r: 5.2 * s,
                start_deg: -165.0,
                sweep_deg: 215.0,
                width: 1.75 * s,
                color: fg,
            },
            OverlayDrawCmd::Circle {
                cx: cx + 3.6 * s,
                cy: cy - 2.8 * s,
                r: 2.1 * s,
                fill: fg,
            },
            OverlayDrawCmd::Circle {
                cx: cx - 1.2 * s,
                cy: cy + 1.0 * s,
                r: 1.45 * s,
                fill: [1.0, 1.0, 1.0, 0.78 * alpha],
            },
        ]),
        _ => push_gear_icon(cx, cy, s * 0.76, fg, cmds),
    }
}

pub fn push_shield_icon(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    let w = 1.65 * s;
    let pts = [
        (cx, cy - 6.2 * s),
        (cx + 5.0 * s, cy - 4.1 * s),
        (cx + 4.5 * s, cy + 0.8 * s),
        (cx + 2.4 * s, cy + 4.2 * s),
        (cx, cy + 6.0 * s),
        (cx - 2.4 * s, cy + 4.2 * s),
        (cx - 4.5 * s, cy + 0.8 * s),
        (cx - 5.0 * s, cy - 4.1 * s),
        (cx, cy - 6.2 * s),
    ];
    for seg in pts.windows(2) {
        cmds.push(ln(seg[0].0, seg[0].1, seg[1].0, seg[1].1, w, fg));
    }
    cmds.extend([
        ln(
            cx - 2.2 * s,
            cy + 0.2 * s,
            cx - 0.5 * s,
            cy + 2.0 * s,
            1.55 * s,
            fg,
        ),
        ln(
            cx - 0.5 * s,
            cy + 2.0 * s,
            cx + 2.6 * s,
            cy - 1.8 * s,
            1.55 * s,
            fg,
        ),
    ]);
}

pub fn push_dock_bar_icon(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: cx - 7.0 * s,
            y: cy - 5.3 * s,
            w: 14.0 * s,
            h: 10.6 * s,
            radius: 2.8 * s,
            fill: [fg[0], fg[1], fg[2], fg[3] * 0.14],
            border: fg,
        },
        OverlayDrawCmd::RoundedPill {
            x: cx - 4.8 * s,
            y: cy + 1.2 * s,
            w: 9.6 * s,
            h: 2.7 * s,
            radius: 1.25 * s,
            fill: fg,
            border: [0.0; 4],
        },
    ]);
    for dx in [-2.6_f32, 0.0, 2.6] {
        cmds.push(OverlayDrawCmd::Circle {
            cx: cx + dx * s,
            cy: cy + 2.55 * s,
            r: 0.72 * s,
            fill: [0.08, 0.20, 0.45, fg[3] * 0.72],
        });
    }
}

pub fn push_desktop_clean_icon(
    cx: f32,
    cy: f32,
    s: f32,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: cx - 6.8 * s,
            y: cy - 5.2 * s,
            w: 13.6 * s,
            h: 10.4 * s,
            radius: 2.6 * s,
            fill: [fg[0], fg[1], fg[2], fg[3] * 0.12],
            border: fg,
        },
        ln(
            cx - 5.2 * s,
            cy + 3.2 * s,
            cx - 1.4 * s,
            cy - 1.2 * s,
            1.45 * s,
            fg,
        ),
        ln(
            cx - 1.4 * s,
            cy - 1.2 * s,
            cx + 1.4 * s,
            cy + 2.0 * s,
            1.45 * s,
            fg,
        ),
        ln(
            cx + 0.6 * s,
            cy + 1.6 * s,
            cx + 2.8 * s,
            cy - 0.6 * s,
            1.35 * s,
            fg,
        ),
        ln(
            cx + 2.8 * s,
            cy - 0.6 * s,
            cx + 5.2 * s,
            cy + 3.2 * s,
            1.35 * s,
            fg,
        ),
        OverlayDrawCmd::Circle {
            cx: cx + 3.2 * s,
            cy: cy - 2.4 * s,
            r: 1.25 * s,
            fill: fg,
        },
    ]);
}

pub fn push_gear_icon(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::StrokeCircle {
            cx,
            cy,
            r: 3.7 * s,
            width: 2.05 * s,
            color: fg,
        },
        OverlayDrawCmd::StrokeCircle {
            cx,
            cy,
            r: 1.9 * s,
            width: 0.9 * s,
            color: [fg[0], fg[1], fg[2], fg[3] * 0.55],
        },
    ]);
    for k in 0..8 {
        let (sa, ca) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        cmds.push(ln(
            cx + ca * 4.15 * s,
            cy + sa * 4.15 * s,
            cx + ca * 5.95 * s,
            cy + sa * 5.95 * s,
            2.1 * s,
            fg,
        ));
    }
}

pub fn push_traffic_lights(s: f32, alpha: f32, hovered: bool, cmds: &mut Vec<OverlayDrawCmd>) {
    for (cx, fill, sym) in [
        (24.0_f32, [1.00, 0.37, 0.34, alpha], "×"),
        (44.0, [1.00, 0.74, 0.18, alpha], "−"),
        (64.0, [0.16, 0.79, 0.25, alpha], "+"),
    ] {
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

pub fn push_tray_chevron_icon(
    cx: f32,
    cy: f32,
    s: f32,
    color: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.extend([
        ln(
            cx - 4.0 * s,
            cy + 1.8 * s,
            cx,
            cy - 2.2 * s,
            1.75 * s,
            color,
        ),
        ln(
            cx,
            cy - 2.2 * s,
            cx + 4.0 * s,
            cy + 1.8 * s,
            1.75 * s,
            color,
        ),
    ]);
}

pub fn push_sparkle_icon(cx: f32, cy: f32, s: f32, col: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    let r = 6.2 * s;
    cmds.extend([
        ln(cx, cy - r, cx, cy + r, 1.8 * s, col),
        ln(cx - r, cy, cx + r, cy, 1.8 * s, col),
        ln(
            cx - 3.6 * s,
            cy - 3.6 * s,
            cx + 3.6 * s,
            cy + 3.6 * s,
            1.2 * s,
            col,
        ),
        ln(
            cx + 3.6 * s,
            cy - 3.6 * s,
            cx - 3.6 * s,
            cy + 3.6 * s,
            1.2 * s,
            col,
        ),
        OverlayDrawCmd::Circle {
            cx,
            cy,
            r: 2.0 * s,
            fill: col,
        },
    ]);
}

pub fn push_autohide_icon(cx: f32, cy: f32, s: f32, col: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: cx - 6.8 * s,
            y: cy - 5.2 * s,
            w: 13.6 * s,
            h: 10.4 * s,
            radius: 2.6 * s,
            fill: [col[0], col[1], col[2], col[3] * 0.12],
            border: col,
        },
        ln(cx - 2.6 * s, cy - 1.2 * s, cx, cy + 1.5 * s, 1.55 * s, col),
        ln(cx, cy + 1.5 * s, cx + 2.6 * s, cy - 1.2 * s, 1.55 * s, col),
        ln(
            cx - 3.6 * s,
            cy + 3.4 * s,
            cx + 3.6 * s,
            cy + 3.4 * s,
            1.45 * s,
            col,
        ),
    ]);
}

pub fn push_windows_preview_icon(
    cx: f32,
    cy: f32,
    s: f32,
    col: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: cx - 6.6 * s,
            y: cy - 4.8 * s,
            w: 9.2 * s,
            h: 6.8 * s,
            radius: 2.0 * s,
            fill: [col[0], col[1], col[2], col[3] * 0.14],
            border: col,
        },
        OverlayDrawCmd::RoundedPill {
            x: cx - 2.4 * s,
            y: cy - 1.8 * s,
            w: 9.2 * s,
            h: 6.8 * s,
            radius: 2.0 * s,
            fill: [col[0], col[1], col[2], col[3] * 0.28],
            border: col,
        },
        OverlayDrawCmd::Circle {
            cx: cx - 0.5 * s,
            cy: cy - 0.1 * s,
            r: 0.72 * s,
            fill: col,
        },
        OverlayDrawCmd::Circle {
            cx: cx + 1.5 * s,
            cy: cy - 0.1 * s,
            r: 0.72 * s,
            fill: col,
        },
    ]);
}

pub fn push_terminal_icon(cx: f32, cy: f32, s: f32, col: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: cx - 6.8 * s,
            y: cy - 5.2 * s,
            w: 13.6 * s,
            h: 10.4 * s,
            radius: 2.6 * s,
            fill: [col[0], col[1], col[2], col[3] * 0.12],
            border: col,
        },
        ln(
            cx - 4.0 * s,
            cy - 2.4 * s,
            cx - 1.2 * s,
            cy + 0.1 * s,
            1.55 * s,
            col,
        ),
        ln(
            cx - 1.2 * s,
            cy + 0.1 * s,
            cx - 4.0 * s,
            cy + 2.6 * s,
            1.55 * s,
            col,
        ),
        ln(
            cx + 0.4 * s,
            cy + 2.6 * s,
            cx + 4.0 * s,
            cy + 2.6 * s,
            1.55 * s,
            col,
        ),
    ]);
}

pub fn push_sun_icon(cx: f32, cy: f32, s: f32, col: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.push(OverlayDrawCmd::Circle {
        cx,
        cy,
        r: 3.1 * s,
        fill: col,
    });
    for k in 0..8 {
        let (sa, ca) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        cmds.push(ln(
            cx + ca * 4.5 * s,
            cy + sa * 4.5 * s,
            cx + ca * 6.5 * s,
            cy + sa * 6.5 * s,
            1.45 * s,
            col,
        ));
    }
}

pub fn push_media_arrows(
    cx: f32,
    cy: f32,
    s: f32,
    right: bool,
    col: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let dir = if right { 1.0 } else { -1.0 };
    for off in [-3.2_f32, 2.2] {
        let x0 = cx + off * dir * s;
        let tip = x0 + 4.4 * dir * s;
        cmds.extend([
            ln(x0, cy - 4.2 * s, tip, cy, 2.0 * s, col),
            ln(x0, cy + 4.2 * s, tip, cy, 2.0 * s, col),
            ln(x0, cy - 4.2 * s, x0, cy + 4.2 * s, 2.0 * s, col),
        ]);
    }
}
