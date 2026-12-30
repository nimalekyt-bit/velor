use render_engine::{OverlayDrawCmd, OverlayTextAlign};

pub use crate::macos_icon_glyphs::{
    push_autohide_icon, push_desktop_clean_icon, push_dock_bar_icon, push_gear_icon,
    push_media_arrows, push_shield_icon, push_sidebar_badge, push_sparkle_icon, push_sun_icon,
    push_terminal_icon, push_traffic_lights, push_tray_chevron_icon, push_windows_preview_icon,
};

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

/// Minimalist macOS-style Ethernet glyph (RJ45 port + pin ticks + cable stem).
pub fn push_ethernet_icon(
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
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: cx - 6.2 * s,
        y: cy - 5.2 * s,
        w: 12.4 * s,
        h: 8.6 * s,
        radius: 2. * s,
        fill: [col[0], col[1], col[2], col[3] * 0.14],
        border: col,
    });
    for dx in [-2.6_f32, 0., 2.6] {
        cmds.push(OverlayDrawCmd::Line {
            x1: cx + dx * s,
            y1: cy - 3.0 * s,
            x2: cx + dx * s,
            y2: cy - 0.5 * s,
            width: 1.2 * s,
            color: col,
        });
    }
    cmds.push(OverlayDrawCmd::Line {
        x1: cx,
        y1: cy + 3.4 * s,
        x2: cx,
        y2: cy + 6.4 * s,
        width: 1.5 * s,
        color: col,
    });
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
    cmds.push(OverlayDrawCmd::Speaker {
        cx,
        cy,
        scale: s,
        volume,
        muted,
        color: fg,
    });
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
    let fill_w = if pct == 0 {
        0.
    } else {
        ((bw - 3.5 * s) * (f32::from(pct.min(100)) / 100.))
            .max(1.)
            .min(bw - 3.5 * s)
    };
    cmds.extend([
        OverlayDrawCmd::TabularText {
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

#[cfg(test)]
mod battery_tests {
    use super::*;
    #[test]
    fn low_battery_fill_does_not_claim_twelve_percent() {
        let mut widths = Vec::new();
        for pct in [0, 5, 50, 100] {
            let mut commands = vec![];
            push_battery_icon(0., 12., 1., pct, [1.; 4], &mut commands);
            let widths_in_order: Vec<_> = commands
                .iter()
                .filter_map(|c| {
                    if let OverlayDrawCmd::RoundedPill { w, .. } = c {
                        Some(*w)
                    } else {
                        None
                    }
                })
                .collect();
            widths.push(widths_in_order[1]);
        }
        assert_eq!(widths[0], 0.);
        assert!(widths[1] <= 1.1);
        assert_eq!(widths[2], 8.25);
        assert_eq!(widths[3], 16.5);
    }
}
