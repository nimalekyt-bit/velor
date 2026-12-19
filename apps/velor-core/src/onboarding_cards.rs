use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::onboarding_ui::{STYLE_IDS, WIN_W};
use crate::state::VelorAppState;

#[allow(clippy::too_many_arguments)]
pub fn push_style_section(
    s: f32,
    alpha: f32,
    dark: bool,
    fg: [f32; 4],
    sub: [f32; 4],
    hovered: Option<usize>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("onboarding-style-label"),
        x: 36.0 * s,
        y: 218.0 * s,
        w: (WIN_W - 72.0) * s,
        h: 18.0 * s,
        color: sub,
        size_px: 11.4 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    let names = ["Glass Dark", "Glass Light", "Frosted", "OLED Stealth"];
    let palettes: &[([f32; 3], [f32; 3], [f32; 3])] = &[
        ([0.06, 0.14, 0.34], [0.14, 0.34, 0.68], [0.10, 0.13, 0.20]),
        ([0.62, 0.80, 0.99], [0.88, 0.94, 1.00], [0.96, 0.98, 1.00]),
        ([0.14, 0.22, 0.36], [0.30, 0.44, 0.64], [0.16, 0.20, 0.28]),
        ([0.01, 0.01, 0.02], [0.05, 0.07, 0.11], [0.04, 0.05, 0.08]),
    ];
    for (i, &id) in STYLE_IDS.iter().enumerate() {
        let active = guard.config.active_theme == id;
        let is_hov = hovered == Some(i);
        let x = 36.0 + i as f32 * 144.0;
        let y = 238.0 - if is_hov && !active { 1.5 } else { 0.0 };
        push_mini_desktop_card(
            x,
            y,
            135.0,
            96.0,
            names[i],
            palettes[i],
            id == "liquid_glass_light",
            active,
            is_hov,
            dark,
            s,
            alpha,
            fg,
            cmds,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn push_mini_desktop_card(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    pal: ([f32; 3], [f32; 3], [f32; 3]),
    is_light: bool,
    active: bool,
    hovered: bool,
    dark: bool,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let (bg, glow, win_c) = pal;
    let ring = if active {
        [0.14, 0.58, 1.0, alpha]
    } else if hovered {
        [1.0, 1.0, 1.0, 0.34 * alpha]
    } else {
        [1.0, 1.0, 1.0, (if dark { 0.14 } else { 0.28 }) * alpha]
    };
    let bar_fill = if is_light {
        [1.0, 1.0, 1.0, 0.65 * alpha]
    } else {
        [0.0, 0.0, 0.0, 0.42 * alpha]
    };
    let dock_fill = if is_light {
        [1.0, 1.0, 1.0, 0.80 * alpha]
    } else {
        [1.0, 1.0, 1.0, 0.18 * alpha]
    };
    let title_col = if active { [0.24, 0.68, 1.0, alpha] } else { fg };
    push_card_chrome(
        x, y, w, bg, glow, win_c, ring, bar_fill, dock_fill, s, alpha, cmds,
    );
    cmds.push(OverlayDrawCmd::Text {
        text: label.to_owned(),
        x: x * s,
        y: (y + 76.0) * s,
        w: w * s,
        h: (h - 76.0) * s,
        color: title_col,
        size_px: 11.4 * s,
        bold: active,
        align: OverlayTextAlign::Center,
    });
    if active {
        push_check_badge(x + w - 13.0, y + 13.0, s, alpha, cmds);
    }
}

#[allow(clippy::too_many_arguments)]
fn push_card_chrome(
    x: f32,
    y: f32,
    w: f32,
    bg: [f32; 3],
    glow: [f32; 3],
    win_c: [f32; 3],
    ring: [f32; 4],
    bar_fill: [f32; 4],
    dock_fill: [f32; 4],
    s: f32,
    alpha: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: 72.0 * s,
            radius: 11.0 * s,
            fill: [bg[0], bg[1], bg[2], 0.96 * alpha],
            border: ring,
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + 6.0) * s,
            y: (y + 18.0) * s,
            w: (w - 12.0) * s,
            h: 46.0 * s,
            radius: 8.0 * s,
            fill: [glow[0], glow[1], glow[2], 0.34 * alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + 2.0) * s,
            y: (y + 2.0) * s,
            w: (w - 4.0) * s,
            h: 9.0 * s,
            radius: 4.5 * s,
            fill: bar_fill,
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + 18.0) * s,
            y: (y + 19.0) * s,
            w: (w - 36.0) * s,
            h: 32.0 * s,
            radius: 6.0 * s,
            fill: [win_c[0], win_c[1], win_c[2], 0.90 * alpha],
            border: [1.0, 1.0, 1.0, 0.22 * alpha],
        },
        OverlayDrawCmd::Circle {
            cx: (x + 25.0) * s,
            cy: (y + 25.0) * s,
            r: 2.0 * s,
            fill: [1.0, 0.37, 0.34, alpha],
        },
        OverlayDrawCmd::Circle {
            cx: (x + 31.0) * s,
            cy: (y + 25.0) * s,
            r: 2.0 * s,
            fill: [1.0, 0.74, 0.18, alpha],
        },
        OverlayDrawCmd::Circle {
            cx: (x + 37.0) * s,
            cy: (y + 25.0) * s,
            r: 2.0 * s,
            fill: [0.16, 0.78, 0.25, alpha],
        },
    ]);
    push_mini_dock(x, y, w, dock_fill, s, alpha, cmds);
}

fn push_mini_dock(
    x: f32,
    y: f32,
    w: f32,
    dock_fill: [f32; 4],
    s: f32,
    alpha: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: (x + 30.0) * s,
        y: (y + 56.0) * s,
        w: (w - 60.0) * s,
        h: 11.5 * s,
        radius: 5.5 * s,
        fill: dock_fill,
        border: [1.0, 1.0, 1.0, 0.30 * alpha],
    });
    let dots = [
        (44.0, [0.18, 0.56, 1.0, alpha]),
        (59.0, [1.0, 0.42, 0.32, alpha]),
        (74.0, [0.22, 0.80, 0.46, alpha]),
        (89.0, [0.76, 0.48, 1.0, alpha]),
    ];
    for (dx, fill) in dots {
        cmds.push(OverlayDrawCmd::Circle {
            cx: (x + dx) * s,
            cy: (y + 61.8) * s,
            r: 2.9 * s,
            fill,
        });
    }
}

fn push_check_badge(bx: f32, by: f32, s: f32, alpha: f32, cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: bx * s,
            cy: by * s,
            r: 8.0 * s,
            fill: [0.04, 0.48, 1.0, alpha],
        },
        OverlayDrawCmd::Line {
            x1: (bx - 3.6) * s,
            y1: (by + 0.2) * s,
            x2: (bx - 1.0) * s,
            y2: (by + 3.0) * s,
            width: 1.9 * s,
            color: [1.0, 1.0, 1.0, alpha],
        },
        OverlayDrawCmd::Line {
            x1: (bx - 1.0) * s,
            y1: (by + 3.0) * s,
            x2: (bx + 4.0) * s,
            y2: (by - 2.6) * s,
            width: 1.9 * s,
            color: [1.0, 1.0, 1.0, alpha],
        },
    ]);
}
