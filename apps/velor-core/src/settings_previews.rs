use config::schema::{ClickFxStyle, IndicatorStyle, LiveWallpaperMode};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::settings_controls::{CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette};

pub fn push_desc_text(text: String, y: f32, p: ThemePalette<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = p.s;
    cmds.push(OverlayDrawCmd::Text {
        text,
        x: CONTENT_X * s,
        y: y * s,
        w: CONTENT_W * s,
        h: 18.0 * s,
        color: p.sub,
        size_px: 11.4 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });
}

#[allow(clippy::too_many_lines)]
pub fn push_indicator_preview_cards(
    y: f32,
    active_style: IndicatorStyle,
    i18n: &I18nService,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let items = [
        (i18n.text("ind-pill"), IndicatorStyle::Pill),
        (i18n.text("ind-dot"), IndicatorStyle::Dot),
        (i18n.text("ind-line"), IndicatorStyle::Line),
        (i18n.text("ind-ring"), IndicatorStyle::Ring),
        (i18n.text("ind-glow"), IndicatorStyle::GlowBar),
    ];
    let gap = 10.0;
    let w = (CONTENT_W - gap * 4.0) / 5.0;
    let h = 68.0;
    let ac = [p.accent[0], p.accent[1], p.accent[2]];

    for (i, (label, style)) in items.into_iter().enumerate() {
        let x = CONTENT_X + i as f32 * (w + gap);
        let sel = active_style == style;
        let fill = if sel {
            [ac[0], ac[1], ac[2], 0.16 * p.alpha]
        } else if p.dark {
            [1.0, 1.0, 1.0, 0.055 * p.alpha]
        } else {
            [0.0, 0.0, 0.0, 0.045 * p.alpha]
        };
        let border = if sel {
            [ac[0], ac[1], ac[2], 0.92 * p.alpha]
        } else {
            [1.0, 1.0, 1.0, 0.12 * p.alpha]
        };
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            radius: 11.0 * s,
            fill,
            border,
        });
        // Miniature dock icon tile inside the card
        let cx = x + w * 0.5;
        let icon_y = y + 10.0;
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: (cx - 12.0) * s,
            y: icon_y * s,
            w: 24.0 * s,
            h: 24.0 * s,
            radius: 6.5 * s,
            fill: [
                ac[0] * 0.55 + 0.18,
                ac[1] * 0.55 + 0.18,
                ac[2] * 0.65 + 0.20,
                0.72 * p.alpha,
            ],
            border: [1.0, 1.0, 1.0, 0.28 * p.alpha],
        });
        // Actual indicator geometry preview beneath miniature icon
        let dummy = core_types::AppItem {
            id: String::new(),
            title: String::new(),
            exe_path: String::new(),
            aumid: None,
            pinned: true,
            primary_hwnd: None,
            window_count: if style == IndicatorStyle::Dot { 2 } else { 1 },
            state: core_types::WindowState::Focused,
            badge_count: 0,
        };
        crate::dock_indicators::draw_single_indicator(
            style,
            &dummy,
            cx * s,
            (y + 42.0) * s,
            true,
            s,
            p.alpha,
            ac,
            0.0,
            cmds,
        );
        cmds.push(OverlayDrawCmd::Text {
            text: label,
            x: x * s,
            y: (y + 49.0) * s,
            w: w * s,
            h: 16.0 * s,
            color: if sel { p.fg } else { p.sub },
            size_px: 10.8 * s,
            bold: sel,
            align: OverlayTextAlign::Center,
        });
        hits.push(ControlRegion {
            x,
            y,
            w,
            h,
            action: ControlAction::SetIndicatorStyle(style),
        });
    }
}

#[allow(clippy::too_many_lines)]
pub fn push_live_bg_cards(
    y: f32,
    active_mode: LiveWallpaperMode,
    i18n: &I18nService,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let modes = [
        (
            i18n.text("live-bg-off"),
            LiveWallpaperMode::Off,
            [0.16, 0.17, 0.21],
            [0.09, 0.10, 0.13],
        ),
        (
            i18n.text("live-bg-mesh"),
            LiveWallpaperMode::LiquidMesh,
            [0.16, 0.52, 0.98],
            [0.48, 0.24, 0.88],
        ),
        (
            i18n.text("live-bg-aurora"),
            LiveWallpaperMode::AuroraWave,
            [0.12, 0.88, 0.66],
            [0.14, 0.28, 0.62],
        ),
        (
            i18n.text("live-bg-rain"),
            LiveWallpaperMode::GlassRain,
            [0.34, 0.44, 0.62],
            [0.14, 0.16, 0.26],
        ),
        (
            i18n.text("live-bg-stars"),
            LiveWallpaperMode::StarParallax,
            [0.22, 0.20, 0.48],
            [0.05, 0.06, 0.14],
        ),
        (
            i18n.text("live-bg-sakura"),
            LiveWallpaperMode::SakuraBloom,
            [0.94, 0.56, 0.72],
            [0.26, 0.10, 0.22],
        ),
        (
            i18n.text("live-bg-winter"),
            LiveWallpaperMode::WinterGlow,
            [0.34, 0.58, 0.88],
            [0.06, 0.12, 0.24],
        ),
    ];
    let gap = 8.0;
    let w = (CONTENT_W - gap * 6.0) / 7.0;
    let h = 64.0;

    for (i, (label, mode, top, bot)) in modes.into_iter().enumerate() {
        let x = CONTENT_X + i as f32 * (w + gap);
        let sel = active_mode == mode;
        let border = if sel {
            [p.accent[0], p.accent[1], p.accent[2], p.alpha]
        } else {
            [1.0, 1.0, 1.0, 0.18 * p.alpha]
        };
        cmds.push(OverlayDrawCmd::GradientPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: (h - 20.0) * s,
            radius: 10.0 * s,
            top: [top[0], top[1], top[2], p.alpha],
            bottom: [bot[0], bot[1], bot[2], p.alpha],
            border,
        });
        // Miniature scene glyph on each card so users recognize it immediately
        push_scene_motif(mode, x + w * 0.5, y + 22.0, s, p.alpha, cmds);
        cmds.push(OverlayDrawCmd::Text {
            text: label,
            x: x * s,
            y: (y + h - 18.0) * s,
            w: w * s,
            h: 18.0 * s,
            color: if sel { p.fg } else { p.sub },
            size_px: 10.8 * s,
            bold: sel,
            align: OverlayTextAlign::Center,
        });
        hits.push(ControlRegion {
            x,
            y,
            w,
            h,
            action: ControlAction::SetLiveWallpaper(mode),
        });
    }
}

#[allow(clippy::too_many_lines)]
fn push_scene_motif(
    mode: LiveWallpaperMode,
    cx: f32,
    cy: f32,
    s: f32,
    a: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let white = [1.0, 1.0, 1.0, 0.72 * a];
    match mode {
        LiveWallpaperMode::Off => cmds.push(OverlayDrawCmd::StrokeCircle {
            cx: cx * s,
            cy: cy * s,
            r: 7.0 * s,
            width: 1.5 * s,
            color: [1.0, 1.0, 1.0, 0.35 * a],
        }),
        LiveWallpaperMode::LiquidMesh => cmds.extend([
            OverlayDrawCmd::Circle {
                cx: (cx - 10.0) * s,
                cy: (cy - 2.0) * s,
                r: 9.0 * s,
                fill: [0.45, 0.85, 1.0, 0.45 * a],
            },
            OverlayDrawCmd::Circle {
                cx: (cx + 10.0) * s,
                cy: (cy + 3.0) * s,
                r: 10.0 * s,
                fill: [0.95, 0.55, 1.0, 0.38 * a],
            },
        ]),
        LiveWallpaperMode::AuroraWave => cmds.push(OverlayDrawCmd::Line {
            x1: (cx - 26.0) * s,
            y1: (cy + 6.0) * s,
            x2: (cx + 26.0) * s,
            y2: (cy + 6.0) * s,
            width: 2.2 * s,
            color: [0.45, 1.0, 0.85, 0.85 * a],
        }),
        LiveWallpaperMode::GlassRain => {
            for dx in [-14.0_f32, -2.0, 11.0] {
                cmds.push(OverlayDrawCmd::Circle {
                    cx: (cx + dx) * s,
                    cy: (cy + dx * 0.2) * s,
                    r: 2.2 * s,
                    fill: white,
                });
            }
        }
        LiveWallpaperMode::StarParallax => {
            for (dx, dy, r) in [
                (-18.0_f32, -5.0_f32, 1.8_f32),
                (2.0, -7.0, 2.5),
                (16.0, 3.0, 1.5),
                (-6.0, 6.0, 1.2),
            ] {
                cmds.push(OverlayDrawCmd::Circle {
                    cx: (cx + dx) * s,
                    cy: (cy + dy) * s,
                    r: r * s,
                    fill: white,
                });
            }
        }
        LiveWallpaperMode::SakuraBloom => {
            for (dx, dy, r) in [
                (-14.0_f32, -4.0_f32, 2.6_f32),
                (0.0, 2.0, 3.0),
                (14.0, -5.0, 2.2),
                (7.0, 6.0, 1.8),
            ] {
                cmds.push(OverlayDrawCmd::Circle {
                    cx: (cx + dx) * s,
                    cy: (cy + dy) * s,
                    r: r * s,
                    fill: [1.0, 0.78, 0.88, 0.88 * a],
                });
            }
        }
        LiveWallpaperMode::WinterGlow => {
            for (dx, dy, r) in [
                (-14.0_f32, -5.0_f32, 2.0_f32),
                (-2.0, 5.0, 1.6),
                (11.0, -4.0, 2.3),
                (14.0, 6.0, 1.4),
            ] {
                cmds.push(OverlayDrawCmd::Circle {
                    cx: (cx + dx) * s,
                    cy: (cy + dy) * s,
                    r: r * s,
                    fill: white,
                });
            }
        }
    }
}

#[allow(clippy::too_many_lines)]
pub fn push_live_dock_preview(
    y: f32,
    time_sec: f32,
    guard: &crate::state::VelorAppState,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let h = 76.0;
    let x = CONTENT_X;
    let w = CONTENT_W;
    let glow_rgb = match guard.config.glow_color_mode {
        config::schema::GlowColorMode::Custom => guard.config.glow_custom_color,
        _ => [
            p.theme.accent_color[0],
            p.theme.accent_color[1],
            p.theme.accent_color[2],
        ],
    };
    let spd = guard.config.glow_speed.clamp(0.2, 2.5);
    let intensity = (guard.config.glow_intensity / 1.5).clamp(0.0, 1.0);
    let wave = 0.5 + 0.5 * (time_sec * 2.6 * spd).sin();
    // Backdrop preview frame mimicking a real desktop strip
    cmds.push(OverlayDrawCmd::GradientPill {
        x: x * s,
        y: y * s,
        w: w * s,
        h: h * s,
        radius: 14.0 * s,
        top: [0.06, 0.08, 0.14, 0.96 * p.alpha],
        bottom: [0.03, 0.04, 0.08, 0.98 * p.alpha],
        border: [1.0, 1.0, 1.0, 0.12 * p.alpha],
    });
    // Miniature dock capsule floating inside preview
    let dw = 290.0;
    let dh = 48.0;
    let dx = x + (w - dw) * 0.5;
    let dy = y + (h - dh) * 0.5;
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: dx * s,
        y: dy * s,
        w: dw * s,
        h: dh * s,
        radius: 14.0 * s,
        fill: [
            p.theme.tint_color[0],
            p.theme.tint_color[1],
            p.theme.tint_color[2],
            0.56 * p.alpha,
        ],
        border: [1.0, 1.0, 1.0, 0.24 * p.alpha],
    });
    let icon_cols = [
        [0.16, 0.56, 1.0],
        [0.98, 0.34, 0.42],
        [0.24, 0.84, 0.58],
        [0.64, 0.38, 0.98],
    ];
    for (i, c) in icon_cols.iter().enumerate() {
        let icx = dx + 55.0 + i as f32 * 60.0;
        let is_active = i == 1;
        let bounce = if is_active { -3.5 * wave } else { 0.0 };
        let icy = dy + 22.0 + bounce;
        if is_active && guard.config.glow_effect != config::schema::GlowEffect::Off {
            let hr = (20.0 + 9.0 * wave * guard.config.glow_radius) * s;
            cmds.push(OverlayDrawCmd::Circle {
                cx: icx * s,
                cy: icy * s,
                r: hr,
                fill: [
                    glow_rgb[0],
                    glow_rgb[1],
                    glow_rgb[2],
                    (0.28 + 0.32 * intensity) * p.alpha,
                ],
            });
        }
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: (icx - 13.0) * s,
            y: (icy - 13.0) * s,
            w: 26.0 * s,
            h: 26.0 * s,
            radius: 7.5 * s,
            fill: [c[0], c[1], c[2], 0.95 * p.alpha],
            border: [1.0, 1.0, 1.0, 0.35 * p.alpha],
        });
        let dummy = core_types::AppItem {
            id: String::new(),
            title: String::new(),
            exe_path: String::new(),
            aumid: None,
            pinned: true,
            primary_hwnd: None,
            window_count: if i == 2 { 2 } else { 1 },
            state: if is_active {
                core_types::WindowState::Focused
            } else {
                core_types::WindowState::Normal
            },
            badge_count: 0,
        };
        crate::dock_indicators::draw_single_indicator(
            guard.config.indicator_style,
            &dummy,
            icx * s,
            (dy + dh - 7.5) * s,
            true,
            s,
            p.alpha,
            glow_rgb,
            time_sec,
            cmds,
        );
    }
    // Live click-FX pulse looping softly on active icon
    if guard.config.click_ripple_enabled && guard.config.click_fx_style != ClickFxStyle::Off {
        let rt = (time_sec * 0.85).fract();
        let rc = dx + 115.0;
        let ry = dy + 22.0;
        cmds.push(OverlayDrawCmd::StrokeCircle {
            cx: rc * s,
            cy: ry * s,
            r: (10.0 + rt * 26.0) * s,
            width: 1.8 * s,
            color: [
                glow_rgb[0],
                glow_rgb[1],
                glow_rgb[2],
                (1.0 - rt) * 0.72 * p.alpha,
            ],
        });
    }
}

pub fn push_click_fx_row(
    y: f32,
    active_fx: ClickFxStyle,
    i18n: &I18nService,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let items = [
        (i18n.text("click-fx-ripple"), ClickFxStyle::Ripple),
        (i18n.text("click-fx-pulse"), ClickFxStyle::PulseGlow),
        (i18n.text("click-fx-spark"), ClickFxStyle::SparkBurst),
        (i18n.text("glow-off"), ClickFxStyle::Off),
    ];
    crate::settings_controls::push_segmented(
        y,
        &items,
        |fx| active_fx == *fx,
        ControlAction::SetClickFxStyle,
        p,
        cmds,
        hits,
    );
}
