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
        draw_single_indicator(
            style, app, ax, ay, horizontal, scale, dim_alpha, accent, time_sec, cmds,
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
    let focused = app.state == WindowState::Focused;
    let minimized = app.state == WindowState::Minimized;
    let multi = app.window_count > 1;
    let pulse = if focused {
        1.0 + 0.10 * (time_sec * 3.2).sin()
    } else {
        1.0
    };
    let a = dim_alpha * if minimized { 0.40 } else { 1.0 };
    // Clean frosted luminous white core (NO ugly hard-edged blue outline box!).
    let core_col = if focused {
        [1.0, 1.0, 1.0, 0.96 * a]
    } else {
        [0.88, 0.91, 0.96, (if multi { 0.78 } else { 0.56 }) * a]
    };
    let soft_glow = if focused {
        [accent[0], accent[1], accent[2], 0.42 * a]
    } else {
        [0.92, 0.95, 1.0, 0.14 * a]
    };

    match style {
        IndicatorStyle::Pill => {
            let len = (if focused {
                14.0 * pulse
            } else if multi {
                6.0
            } else {
                5.0
            }) * scale;
            let th = 3.0 * scale;
            let (w, h) = if horizontal { (len, th) } else { (th, len) };
            let offsets: &[f32] = if multi && !focused {
                &[-4.8, 4.8]
            } else {
                &[0.0]
            };
            for &off in offsets {
                let (ox, oy) = if horizontal {
                    (off * scale, 0.0)
                } else {
                    (0.0, off * scale)
                };
                if focused {
                    cmds.push(OverlayDrawCmd::RadialGlow {
                        cx: cx + ox,
                        cy: cy + oy,
                        r: (len * 0.85 + 6.0 * scale),
                        color: soft_glow,
                    });
                }
                cmds.push(OverlayDrawCmd::RoundedPill {
                    x: cx + ox - w * 0.5,
                    y: cy + oy - h * 0.5,
                    w,
                    h,
                    radius: h * 0.5,
                    fill: core_col,
                    border: [0.0; 4],
                });
            }
        }
        IndicatorStyle::Dot => {
            let r = (if focused { 2.7 * pulse } else { 2.2 }) * scale;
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
            let len = (if focused {
                22.0 * pulse
            } else if multi {
                14.0
            } else {
                8.0
            }) * scale;
            let th = 1.9 * scale;
            let (w, h) = if horizontal { (len, th) } else { (th, len) };
            if focused {
                cmds.push(OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: len * 0.72,
                    color: [soft_glow[0], soft_glow[1], soft_glow[2], 0.36 * a],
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
            let r = (if focused { 3.1 * pulse } else { 2.6 }) * scale;
            if focused {
                cmds.push(OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: r * 3.4,
                    color: [soft_glow[0], soft_glow[1], soft_glow[2], 0.32 * a],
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
            let len = (if focused {
                22.0 * pulse
            } else if multi {
                14.0
            } else {
                8.0
            }) * scale;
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
                    (if focused { 0.52 } else { 0.22 }) * a,
                ],
            });
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: cx - w * 0.5,
                y: cy - h * 0.5,
                w,
                h,
                radius: h * 0.5,
                fill: core_col,
                border: [0.0; 4],
            });
        }
    }
}
