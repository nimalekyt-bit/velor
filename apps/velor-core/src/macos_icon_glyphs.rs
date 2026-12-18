use render_engine::{OverlayDrawCmd, OverlayTextAlign};

pub fn push_sidebar_badge(
    x: f32,
    y: f32,
    s: f32,
    tab_idx: usize,
    alpha: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let (top, bot) = match tab_idx {
        0 => ([0.95, 0.36, 0.68, alpha], [0.58, 0.28, 0.92, alpha]),
        1 => ([0.16, 0.72, 0.90, alpha], [0.18, 0.42, 0.94, alpha]),
        2 => ([0.22, 0.62, 1.00, alpha], [0.10, 0.38, 0.88, alpha]),
        3 => ([1.00, 0.62, 0.20, alpha], [0.92, 0.34, 0.16, alpha]),
        _ => ([0.26, 0.78, 0.52, alpha], [0.14, 0.52, 0.38, alpha]),
    };
    cmds.push(OverlayDrawCmd::GradientPill {
        x: x * s,
        y: y * s,
        w: 22.0 * s,
        h: 22.0 * s,
        radius: 6.0 * s,
        top,
        bottom: bot,
        border: [1.0, 1.0, 1.0, 0.40 * alpha],
    });
    let cx = (x + 11.0) * s;
    let cy = (y + 11.0) * s;
    let fg = [1.0, 1.0, 1.0, alpha];
    match tab_idx {
        0 => {
            cmds.push(OverlayDrawCmd::Circle {
                cx: cx - 2.2 * s,
                cy: cy + 1.0 * s,
                r: 3.4 * s,
                fill: fg,
            });
            cmds.push(OverlayDrawCmd::Circle {
                cx: cx + 2.8 * s,
                cy: cy - 2.6 * s,
                r: 2.2 * s,
                fill: [1.0, 1.0, 1.0, 0.75 * alpha],
            });
        }
        1 => push_desktop_clean_icon(cx, cy, s * 0.62, fg, cmds),
        2 => push_dock_bar_icon(cx, cy, s * 0.66, fg, cmds),
        3 => {
            cmds.push(OverlayDrawCmd::Arc {
                cx,
                cy: cy + 2.0 * s,
                r: 5.5 * s,
                start_deg: -165.0,
                sweep_deg: 150.0,
                width: 1.8 * s,
                color: fg,
            });
            cmds.push(OverlayDrawCmd::Circle {
                cx: cx + 3.2 * s,
                cy: cy + 2.2 * s,
                r: 1.9 * s,
                fill: fg,
            });
        }
        _ => push_gear_icon(cx, cy, s * 0.66, fg, cmds),
    }
}

pub fn push_shield_icon(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::Line {
            x1: cx,
            y1: cy - 6.0 * s,
            x2: cx - 4.8 * s,
            y2: cy - 3.6 * s,
            width: 1.65 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx,
            y1: cy - 6.0 * s,
            x2: cx + 4.8 * s,
            y2: cy - 3.6 * s,
            width: 1.65 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx - 4.8 * s,
            y1: cy - 3.6 * s,
            x2: cx - 3.6 * s,
            y2: cy + 2.4 * s,
            width: 1.65 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx + 4.8 * s,
            y1: cy - 3.6 * s,
            x2: cx + 3.6 * s,
            y2: cy + 2.4 * s,
            width: 1.65 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx - 3.6 * s,
            y1: cy + 2.4 * s,
            x2: cx,
            y2: cy + 5.8 * s,
            width: 1.65 * s,
            color: fg,
        },
        OverlayDrawCmd::Line {
            x1: cx + 3.6 * s,
            y1: cy + 2.4 * s,
            x2: cx,
            y2: cy + 5.8 * s,
            width: 1.65 * s,
            color: fg,
        },
        OverlayDrawCmd::Circle {
            cx,
            cy: cy - 0.5 * s,
            r: 1.6 * s,
            fill: fg,
        },
    ]);
}

pub fn push_dock_bar_icon(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: cx - 6.8 * s,
            y: cy - 5.2 * s,
            w: 13.6 * s,
            h: 10.4 * s,
            radius: 2.8 * s,
            fill: [0.0; 4],
            border: fg,
        },
        OverlayDrawCmd::RoundedPill {
            x: cx - 4.4 * s,
            y: cy + 1.4 * s,
            w: 8.8 * s,
            h: 2.2 * s,
            radius: 1.0 * s,
            fill: fg,
            border: [0.0; 4],
        },
    ]);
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
            x: cx - 6.6 * s,
            y: cy - 5.2 * s,
            w: 13.2 * s,
            h: 10.4 * s,
            radius: 2.6 * s,
            fill: [0.0; 4],
            border: fg,
        },
        OverlayDrawCmd::Arc {
            cx: cx - 1.2 * s,
            cy: cy + 3.2 * s,
            r: 4.5 * s,
            start_deg: -140.0,
            sweep_deg: 105.0,
            width: 1.5 * s,
            color: fg,
        },
        OverlayDrawCmd::Circle {
            cx: cx + 3.2 * s,
            cy: cy - 1.8 * s,
            r: 1.3 * s,
            fill: fg,
        },
    ]);
}

pub fn push_gear_icon(cx: f32, cy: f32, s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.push(OverlayDrawCmd::StrokeCircle {
        cx,
        cy,
        r: 3.6 * s,
        width: 1.7 * s,
        color: fg,
    });
    cmds.push(OverlayDrawCmd::Circle {
        cx,
        cy,
        r: 1.2 * s,
        fill: fg,
    });
    for k in 0..6 {
        let ang = k as f32 * std::f32::consts::FRAC_PI_3;
        let (sa, ca) = ang.sin_cos();
        cmds.push(OverlayDrawCmd::Line {
            x1: cx + ca * 4.2 * s,
            y1: cy + sa * 4.2 * s,
            x2: cx + ca * 6.0 * s,
            y2: cy + sa * 6.0 * s,
            width: 1.7 * s,
            color: fg,
        });
    }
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

pub fn push_sparkle_icon(cx: f32, cy: f32, s: f32, col: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    let r = 6.2 * s;
    cmds.extend([
        OverlayDrawCmd::Line {
            x1: cx,
            y1: cy - r,
            x2: cx,
            y2: cy + r,
            width: 1.8 * s,
            color: col,
        },
        OverlayDrawCmd::Line {
            x1: cx - r,
            y1: cy,
            x2: cx + r,
            y2: cy,
            width: 1.8 * s,
            color: col,
        },
        OverlayDrawCmd::Line {
            x1: cx - 3.6 * s,
            y1: cy - 3.6 * s,
            x2: cx + 3.6 * s,
            y2: cy + 3.6 * s,
            width: 1.2 * s,
            color: col,
        },
        OverlayDrawCmd::Line {
            x1: cx + 3.6 * s,
            y1: cy - 3.6 * s,
            x2: cx - 3.6 * s,
            y2: cy + 3.6 * s,
            width: 1.2 * s,
            color: col,
        },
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
            fill: [0.0; 4],
            border: col,
        },
        OverlayDrawCmd::Line {
            x1: cx - 2.8 * s,
            y1: cy - 0.8 * s,
            x2: cx,
            y2: cy + 2.0 * s,
            width: 1.6 * s,
            color: col,
        },
        OverlayDrawCmd::Line {
            x1: cx,
            y1: cy + 2.0 * s,
            x2: cx + 2.8 * s,
            y2: cy - 0.8 * s,
            width: 1.6 * s,
            color: col,
        },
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
            x: cx - 6.4 * s,
            y: cy - 4.4 * s,
            w: 8.8 * s,
            h: 6.6 * s,
            radius: 1.8 * s,
            fill: [0.0; 4],
            border: col,
        },
        OverlayDrawCmd::RoundedPill {
            x: cx - 2.0 * s,
            y: cy - 1.6 * s,
            w: 8.8 * s,
            h: 6.6 * s,
            radius: 1.8 * s,
            fill: [col[0], col[1], col[2], col[3] * 0.22],
            border: col,
        },
    ]);
}

pub fn push_terminal_icon(cx: f32, cy: f32, s: f32, col: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::Line {
            x1: cx - 4.8 * s,
            y1: cy - 3.6 * s,
            x2: cx - 0.8 * s,
            y2: cy,
            width: 1.75 * s,
            color: col,
        },
        OverlayDrawCmd::Line {
            x1: cx - 0.8 * s,
            y1: cy,
            x2: cx - 4.8 * s,
            y2: cy + 3.6 * s,
            width: 1.75 * s,
            color: col,
        },
        OverlayDrawCmd::Line {
            x1: cx + 0.8 * s,
            y1: cy + 3.6 * s,
            x2: cx + 5.2 * s,
            y2: cy + 3.6 * s,
            width: 1.75 * s,
            color: col,
        },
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
        let ang = k as f32 * std::f32::consts::FRAC_PI_4;
        let (sa, ca) = ang.sin_cos();
        cmds.push(OverlayDrawCmd::Line {
            x1: cx + ca * 4.5 * s,
            y1: cy + sa * 4.5 * s,
            x2: cx + ca * 6.5 * s,
            y2: cy + sa * 6.5 * s,
            width: 1.45 * s,
            color: col,
        });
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
        let tip_x = x0 + 4.4 * dir * s;
        cmds.extend([
            OverlayDrawCmd::Line {
                x1: x0,
                y1: cy - 4.2 * s,
                x2: tip_x,
                y2: cy,
                width: 2.0 * s,
                color: col,
            },
            OverlayDrawCmd::Line {
                x1: x0,
                y1: cy + 4.2 * s,
                x2: tip_x,
                y2: cy,
                width: 2.0 * s,
                color: col,
            },
            OverlayDrawCmd::Line {
                x1: x0,
                y1: cy - 4.2 * s,
                x2: x0,
                y2: cy + 4.2 * s,
                width: 2.0 * s,
                color: col,
            },
        ]);
    }
}
