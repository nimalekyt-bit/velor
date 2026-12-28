use config::ThemeConfig;
use config::schema::{GlowColorMode, IndicatorStyle};
use core_types::{AppItem, DockPosition, WindowState};
use physics::layout::LayoutFrame;
use render_engine::OverlayDrawCmd;

use crate::frame_render::main_dock_island;
use crate::state::VelorAppState;

#[allow(clippy::too_many_arguments)]
pub fn push_styled_indicators(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    dim_alpha: f32,
    time_sec: f32,
    slide: [f32; 2],
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let island = main_dock_island(cur_frame, guard.config.layout);
    let sb = cur_frame.surface_bounds;
    let pos = guard.config.position;
    let horizontal = matches!(pos, DockPosition::Bottom | DockPosition::Top);
    let style = guard.config.indicator_style;
    let accent = if guard.config.glow_color_mode == GlowColorMode::Custom {
        guard.config.glow_custom_color
    } else {
        [
            theme.accent_color[0],
            theme.accent_color[1],
            theme.accent_color[2],
        ]
    };

    let clock = if guard.config.animation_preset == config::schema::AnimationPreset::ReduceMotion
        || !guard.config.glow_idle_flow
    {
        0.0
    } else {
        time_sec
    };
    let strength = if crate::glow_style::effective_glow_mode(&guard.config, theme) > 0.0 {
        guard.config.glow_intensity.clamp(0.0, 1.2)
    } else {
        0.0
    };
    for (idx, item) in cur_frame.items.iter().enumerate() {
        let Some(app) = guard.apps.get(idx) else {
            continue;
        };
        if app.window_count == 0 {
            continue;
        }
        let def_axis = if horizontal {
            item.rect.x + item.rect.width * 0.5
        } else {
            item.rect.y + item.rect.height * 0.5
        };
        let smooth_axis = guard.icon_x_offsets.get(idx).map_or(def_axis, |s| s.value);
        let (ax, ay) = match pos {
            DockPosition::Bottom => (
                (smooth_axis - sb.x) * scale + slide[0],
                (island.y + island.height - 8.2 - sb.y) * scale + slide[1],
            ),
            DockPosition::Top => (
                (smooth_axis - sb.x) * scale + slide[0],
                (island.y + 8.2 - sb.y) * scale + slide[1],
            ),
            DockPosition::Left => (
                (island.x + 8.2 - sb.x) * scale + slide[0],
                (smooth_axis - sb.y) * scale + slide[1],
            ),
            DockPosition::Right => (
                (island.x + island.width - 8.2 - sb.x) * scale + slide[0],
                (smooth_axis - sb.y) * scale + slide[1],
            ),
        };
        let focus = guard
            .icon_focus
            .get(idx)
            .map_or(0.0, |v| v.value.clamp(0.0, 1.0));
        paint_indicator(
            style, app, ax, ay, horizontal, scale, dim_alpha, accent, clock, focus, strength, cmds,
        );
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn draw_single_indicator(
    style: IndicatorStyle,
    app: &AppItem,
    cx: f32,
    cy: f32,
    horizontal: bool,
    scale: f32,
    dim_alpha: f32,
    accent: [f32; 3],
    time_sec: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    paint_indicator(
        style,
        app,
        cx,
        cy,
        horizontal,
        scale,
        dim_alpha,
        accent,
        time_sec,
        f32::from(app.state == WindowState::Focused),
        1.0,
        cmds,
    );
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn paint_indicator(
    style: IndicatorStyle,
    app: &AppItem,
    cx: f32,
    cy: f32,
    horizontal: bool,
    scale: f32,
    dim_alpha: f32,
    accent: [f32; 3],
    time_sec: f32,
    focus: f32,
    strength: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let focused = focus > 0.005;
    let multi = app.window_count > 1;
    let pulse = 1.0 + 0.038 * focus * (time_sec * 2.4).sin();
    let a = dim_alpha
        * if app.state == WindowState::Minimized {
            0.42
        } else {
            1.0
        };
    let idle = if multi { 0.76 } else { 0.58 };
    let core_col = [
        0.88 + focus * 0.12,
        0.91 + focus * 0.09,
        0.96 + focus * 0.04,
        (idle + (0.98 - idle) * focus) * a,
    ];
    let soft_glow = [accent[0], accent[1], accent[2], 0.54 * a * focus * strength];

    match style {
        IndicatorStyle::Pill => {
            // Two marks for a group merge continuously into one active capsule.
            let spread = if multi { 4.3 * (1.0 - focus) } else { 0.0 };
            let length = (5.0 + focus * (16.0 * pulse - 5.0)) * scale;
            let th = (2.8 + 0.6 * focus) * scale;
            if focused && strength > 0.0 {
                for (radius, opacity) in [(16.0, 0.42), (7.0, 0.82)] {
                    cmds.push(OverlayDrawCmd::RadialGlow {
                        cx,
                        cy,
                        r: scale * radius * pulse,
                        color: [accent[0], accent[1], accent[2], soft_glow[3] * opacity],
                    });
                }
            }
            let offsets = if multi { [-spread, spread] } else { [0.0; 2] };
            for (i, off) in offsets.into_iter().enumerate() {
                if i == 1 && spread < 0.01 {
                    break;
                }
                let offset = off * scale;
                let (w, h, x, y) = if horizontal {
                    (length, th, cx + offset, cy)
                } else {
                    (th, length, cx, cy + offset)
                };
                let mut fill = core_col;
                if i == 1 {
                    fill[3] *= 1.0 - focus;
                }
                cmds.push(OverlayDrawCmd::RoundedPill {
                    x: x - w * 0.5,
                    y: y - h * 0.5,
                    w,
                    h,
                    radius: th * 0.5,
                    fill,
                    border: [0.0; 4],
                });
            }
        }
        IndicatorStyle::Dot => {
            let r = (2.2 + focus * (2.7 * pulse - 2.2)) * scale;
            let count = app.window_count.clamp(1, 3);
            let step = 6.6 * scale;
            let start = -step * (count as f32 - 1.0) * 0.5;
            for i in 0..count {
                let off = start + i as f32 * step;
                let (ox, oy) = if horizontal { (off, 0.0) } else { (0.0, off) };
                if focused {
                    cmds.push(OverlayDrawCmd::RadialGlow {
                        cx: cx + ox,
                        cy: cy + oy,
                        r: r * 3.8,
                        color: soft_glow,
                    });
                }
                cmds.push(OverlayDrawCmd::Circle {
                    cx: cx + ox,
                    cy: cy + oy,
                    r,
                    fill: core_col,
                });
            }
        }
        IndicatorStyle::Line => {
            let idle_len = if multi { 14.0 } else { 8.0 };
            let len = (idle_len + (22.0 * pulse - idle_len) * focus) * scale;
            let th = 1.9 * scale;
            let (w, h) = if horizontal { (len, th) } else { (th, len) };
            if focused {
                cmds.push(OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: len * 0.72,
                    color: [
                        soft_glow[0],
                        soft_glow[1],
                        soft_glow[2],
                        0.36 * a * focus * strength,
                    ],
                });
            }
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: cx - w * 0.5,
                y: cy - h * 0.5,
                w,
                h,
                radius: th * 0.5,
                fill: core_col,
                border: [0.0; 4],
            });
        }
        IndicatorStyle::Ring => {
            let r = (2.6 + focus * (3.1 * pulse - 2.6)) * scale;
            if focused {
                cmds.push(OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: r * 3.4,
                    color: [
                        soft_glow[0],
                        soft_glow[1],
                        soft_glow[2],
                        0.32 * a * focus * strength,
                    ],
                });
            }
            cmds.push(OverlayDrawCmd::StrokeCircle {
                cx,
                cy,
                r,
                width: 1.35 * scale,
                color: core_col,
            });
            if multi {
                cmds.push(OverlayDrawCmd::Circle {
                    cx,
                    cy,
                    r: 1.05 * scale,
                    fill: core_col,
                });
            }
        }
        IndicatorStyle::GlowBar => {
            let idle_len = if multi { 14.0 } else { 8.0 };
            let len = (idle_len + (22.0 * pulse - idle_len) * focus) * scale;
            let th = 2.4 * scale;
            let (w, h) = if horizontal { (len, th) } else { (th, len) };
            // Smooth optical radial bloom (zero hard-edged blue outline box!).
            cmds.push(OverlayDrawCmd::RadialGlow {
                cx,
                cy,
                r: len * (if focused { 0.92 } else { 0.65 }),
                color: [
                    soft_glow[0],
                    soft_glow[1],
                    soft_glow[2],
                    (0.22 + 0.30 * focus) * a * strength,
                ],
            });
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: cx - w * 0.5,
                y: cy - h * 0.5,
                w,
                h,
                radius: th * 0.5,
                fill: core_col,
                border: [0.0; 4],
            });
        }
    }
}
