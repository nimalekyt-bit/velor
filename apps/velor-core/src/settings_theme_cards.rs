use config::ThemeConfig;
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::macos_icons::{push_search_icon, push_sidebar_badge, push_traffic_lights};
use crate::settings_controls::{ControlAction, ControlRegion, ThemePalette};

#[allow(clippy::too_many_arguments)]
pub fn push_settings_chrome(
    i18n: &I18nService,
    win_w: f32,
    win_h: f32,
    s: f32,
    alpha: f32,
    dark: bool,
    fg: [f32; 4],
    sub: [f32; 4],
    active_tab: usize,
    hovered_tab: Option<usize>,
    pill_y: f32,
    lights_hovered: bool,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let divider_col = if dark {
        [1.0, 1.0, 1.0, 0.09 * alpha]
    } else {
        [0.0, 0.0, 0.0, 0.08 * alpha]
    };
    let nav_pill = if dark {
        [1.0, 1.0, 1.0, 0.09 * alpha]
    } else {
        [0.0, 0.0, 0.0, 0.06 * alpha]
    };
    push_chrome_surfaces(
        win_w,
        win_h,
        s,
        alpha,
        dark,
        divider_col,
        nav_pill,
        pill_y,
        cmds,
    );
    push_profile_and_header(i18n, s, alpha, fg, sub, lights_hovered, cmds);
    push_sidebar_tabs(i18n, s, alpha, dark, fg, active_tab, hovered_tab, cmds);
}

#[allow(clippy::too_many_arguments)]
fn push_chrome_surfaces(
    win_w: f32,
    win_h: f32,
    s: f32,
    alpha: f32,
    dark: bool,
    divider_col: [f32; 4],
    nav_pill: [f32; 4],
    pill_y: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let side_fill = if dark {
        [0.10, 0.11, 0.14, 0.38 * alpha]
    } else {
        [0.92, 0.94, 0.98, 0.48 * alpha]
    };
    let content_fill = if dark {
        [0.118, 0.122, 0.141, 0.96 * alpha]
    } else {
        [0.961, 0.961, 0.969, 0.98 * alpha]
    };
    let toolbar_fill = if dark {
        [1.0, 1.0, 1.0, 0.025 * alpha]
    } else {
        [1.0, 1.0, 1.0, 0.45 * alpha]
    };
    let pills = [
        (0.0, 0.0, 206.0 * s, win_h * s, 0.0, side_fill, [0.0; 4]),
        (
            206.0 * s,
            0.0,
            (win_w - 206.0) * s,
            win_h * s,
            0.0,
            content_fill,
            [0.0; 4],
        ),
        (
            206.0 * s,
            0.0,
            (win_w - 206.0) * s,
            52.0 * s,
            0.0,
            toolbar_fill,
            [0.0; 4],
        ),
        (
            222.0 * s,
            12.0 * s,
            50.0 * s,
            26.0 * s,
            7.5 * s,
            nav_pill,
            divider_col,
        ),
        (
            14.0 * s,
            46.0 * s,
            180.0 * s,
            28.0 * s,
            7.5 * s,
            nav_pill,
            divider_col,
        ),
        (
            14.0 * s,
            pill_y * s,
            180.0 * s,
            30.0 * s,
            7.5 * s,
            [0.04, 0.52, 1.00, 0.96 * alpha],
            [1.0, 1.0, 1.0, 0.16 * alpha],
        ),
    ];
    cmds.push(OverlayDrawCmd::PushClipRounded {
        x: 0.0,
        y: 0.0,
        w: win_w * s,
        h: win_h * s,
        radius: 16.0 * s,
    });
    push_chrome_primitives(win_w, win_h, s, divider_col, &pills, cmds);
}

type ChromePillSpec = (f32, f32, f32, f32, f32, [f32; 4], [f32; 4]);

fn push_chrome_primitives(
    win_w: f32,
    win_h: f32,
    s: f32,
    divider_col: [f32; 4],
    pills: &[ChromePillSpec],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    for &(x, y, w, h, radius, fill, border) in pills {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x,
            y,
            w,
            h,
            radius,
            fill,
            border,
        });
    }
    for &(x1, y1, x2, y2) in &[
        (206.0 * s, 0.0, 206.0 * s, win_h * s),
        (206.0 * s, 52.0 * s, win_w * s, 52.0 * s),
        (18.0 * s, 212.0 * s, 190.0 * s, 212.0 * s),
    ] {
        cmds.push(OverlayDrawCmd::Line {
            x1,
            y1,
            x2,
            y2,
            width: 1.0,
            color: divider_col,
        });
    }
}

fn push_profile_and_header(
    i18n: &I18nService,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    sub: [f32; 4],
    lights_hovered: bool,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    push_traffic_lights(s, alpha, lights_hovered, cmds);
    push_search_icon(29.0 * s, 60.0 * s, s * 0.78, sub, cmds);
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "Velor".to_owned());
    let initial = user
        .chars()
        .next()
        .unwrap_or('V')
        .to_uppercase()
        .to_string();
    cmds.extend([
        OverlayDrawCmd::Text {
            text: "‹   ›".to_owned(),
            x: 222.0 * s,
            y: 12.0 * s,
            w: 50.0 * s,
            h: 26.0 * s,
            color: fg,
            size_px: 14.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
        OverlayDrawCmd::Text {
            text: i18n.text("settings-search"),
            x: 42.0 * s,
            y: 46.0 * s,
            w: 144.0 * s,
            h: 28.0 * s,
            color: sub,
            size_px: 12.0 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Circle {
            cx: 32.0 * s,
            cy: 104.0 * s,
            r: 15.5 * s,
            fill: [0.04, 0.48, 1.00, 0.88 * alpha],
        },
        OverlayDrawCmd::Text {
            text: initial,
            x: 16.5 * s,
            y: 88.5 * s,
            w: 31.0 * s,
            h: 31.0 * s,
            color: [1.0, 1.0, 1.0, alpha],
            size_px: 14.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
        OverlayDrawCmd::Text {
            text: user,
            x: 54.0 * s,
            y: 88.0 * s,
            w: 138.0 * s,
            h: 18.0 * s,
            color: fg,
            size_px: 12.6 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: i18n.text("settings-profile-sub"),
            x: 54.0 * s,
            y: 106.0 * s,
            w: 138.0 * s,
            h: 15.0 * s,
            color: sub,
            size_px: 10.6 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
}

#[allow(clippy::too_many_arguments)]
fn push_sidebar_tabs(
    i18n: &I18nService,
    s: f32,
    alpha: f32,
    dark: bool,
    fg: [f32; 4],
    active_tab: usize,
    hovered_tab: Option<usize>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let tab_keys = [
        "settings-tab-appearance",
        "settings-tab-wallpapers",
        "settings-tab-dock",
        "settings-tab-animations",
        "settings-tab-system",
    ];
    for (i, key) in tab_keys.iter().enumerate() {
        let y = 142.0 + i as f32 * 34.0;
        let active = active_tab == i;
        if !active && hovered_tab == Some(i) {
            let hcol = if dark {
                [1.0, 1.0, 1.0, 0.08 * alpha]
            } else {
                [0.0, 0.0, 0.0, 0.05 * alpha]
            };
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: 14.0 * s,
                y: y * s,
                w: 180.0 * s,
                h: 30.0 * s,
                radius: 7.5 * s,
                fill: hcol,
                border: [0.0; 4],
            });
        }
        push_sidebar_badge(22.0, y + 4.0, s, i, alpha, cmds);
        cmds.push(OverlayDrawCmd::Text {
            text: i18n.text(key),
            x: 50.0 * s,
            y: y * s,
            w: 136.0 * s,
            h: 30.0 * s,
            color: if active { [1.0, 1.0, 1.0, alpha] } else { fg },
            size_px: 12.6 * s,
            bold: active,
            align: OverlayTextAlign::Left,
        });
    }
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
        "tahoe_sapphire" => ([0.08, 0.52, 0.96], [0.04, 0.18, 0.44]),
        "cyber_neon" => ([0.78, 0.14, 0.82], [0.04, 0.28, 0.46]),
        "rose_quartz" => ([0.88, 0.36, 0.62], [0.24, 0.08, 0.18]),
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
    let th = 54.0;
    let (top, bot) = preview_wallpaper(id, p.alpha);
    let ring = if active {
        [p.accent[0], p.accent[1], p.accent[2], p.alpha]
    } else if p.dark {
        [1.0, 1.0, 1.0, 0.16 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.14 * p.alpha]
    };
    cmds.push(OverlayDrawCmd::GradientPill {
        x: x * s,
        y: y * s,
        w: w * s,
        h: th * s,
        radius: 9.0 * s,
        top,
        bottom: bot,
        border: ring,
    });
    push_mini_desktop_chrome(x, y, w, th, t, p, cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: t.name.clone(),
        x: x * s,
        y: (y + th + 3.0) * s,
        w: w * s,
        h: 18.0 * s,
        color: if active { p.fg } else { p.sub },
        size_px: 10.6 * s,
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
            h: 6.0 * s,
            radius: 3.0 * s,
            fill: with_a(t.tint_color, 0.72 * p.alpha),
            border: rim_border,
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + 16.0) * s,
            y: (y + 12.0) * s,
            w: (w - 32.0) * s,
            h: 27.0 * s,
            radius: 5.0 * s,
            fill: win_bg,
            border: [1.0, 1.0, 1.0, 0.22 * p.alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: (x + w * 0.5 - 26.0) * s,
            y: (y + th - 9.5) * s,
            w: 52.0 * s,
            h: 6.0 * s,
            radius: 3.0 * s,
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
            cx: (x + 22.0 + idx as f32 * 5.0) * s,
            cy: (y + 17.5) * s,
            r: 1.55 * s,
            fill: *col,
        });
    }
}

pub fn push_settings_hover_highlight(
    hit: Option<&ControlRegion>,
    dark: bool,
    s: f32,
    alpha: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    if let Some(hit) = hit
        && !matches!(
            hit.action,
            ControlAction::SliderIconSize
                | ControlAction::SliderMag
                | ControlAction::SliderSpacing
                | ControlAction::SliderGlowIntensity
                | ControlAction::SliderGlowHue
                | ControlAction::SliderGlowSat
                | ControlAction::SliderGlowRadius
                | ControlAction::SliderGlowSpeed
                | ControlAction::SelectTheme(_)
                | ControlAction::SelectWallpaper(_)
        )
    {
        let hcol = if dark {
            [1.0, 1.0, 1.0, 0.05 * alpha]
        } else {
            [0.0, 0.0, 0.0, 0.04 * alpha]
        };
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: hit.x * s,
            y: hit.y * s,
            w: hit.w * s,
            h: hit.h * s,
            radius: 8.0 * s,
            fill: hcol,
            border: [0.0; 4],
        });
    }
}

pub fn is_dark_luma(tint: [f32; 4]) -> bool {
    0.2126 * tint[0] + 0.7152 * tint[1] + 0.0722 * tint[2] < 0.46
}

pub fn push_outer_rim(
    w: f32,
    h: f32,
    s: f32,
    alpha: f32,
    dark: bool,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: 0.0,
        y: 0.0,
        w: w * s,
        h: h * s,
        radius: 16.0 * s,
        fill: [0.0; 4],
        border: if dark {
            [1.0, 1.0, 1.0, 0.16 * alpha]
        } else {
            [0.0, 0.0, 0.0, 0.10 * alpha]
        },
    });
}
