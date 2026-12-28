use config::ThemeConfig;
use config::schema::{ClickFxStyle, GlowColorMode};
use core_types::DockPosition;
use physics::layout::LayoutFrame;
use render_engine::OverlayDrawCmd;

use crate::frame_render::{RenderContext, main_dock_island};
use crate::state::VelorAppState;

#[derive(Debug, Clone, Copy)]
pub struct ClickRipple {
    pub x_dip: f32,
    pub y_dip: f32,
    pub age_sec: f32,
    pub color: [f32; 3],
    pub style: ClickFxStyle,
}

pub fn spawn_click_ripple(state: &mut VelorAppState, x_dip: f32, y_dip: f32, color: [f32; 3]) {
    let style = state.config.click_fx_style;
    if !state.config.click_ripple_enabled || style == ClickFxStyle::Off {
        return;
    }
    state.click_ripples.push(ClickRipple {
        x_dip,
        y_dip,
        age_sec: 0.0,
        color,
        style,
    });
    if state.click_ripples.len() > 8 {
        state.click_ripples.remove(0);
    }
}

pub fn step_click_ripples(state: &mut VelorAppState, dt: f32) -> bool {
    if state.click_ripples.is_empty() {
        return false;
    }
    for r in &mut state.click_ripples {
        r.age_sec += dt;
    }
    state.click_ripples.retain(|r| r.age_sec < 0.48);
    !state.click_ripples.is_empty()
}

#[allow(clippy::too_many_arguments)]
pub fn draw_dock_fx_overlays(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    dim_alpha: f32,
    time_sec: f32,
    slide: [f32; 2],
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };
    let sb = cur_frame.surface_bounds;
    let island = main_dock_island(cur_frame, guard.config.layout);
    let horiz = matches!(
        guard.config.position,
        DockPosition::Bottom | DockPosition::Top
    );
    let span =
        guard
            .island_width_spring
            .value
            .max(if horiz { island.width } else { island.height });
    let (cw, ch) = if horiz {
        (span, island.height)
    } else {
        (island.width, span)
    };
    let icx = island.x + island.width * 0.5;
    let icy = island.y + island.height * 0.5;
    let mut cmds = Vec::with_capacity(72);
    cmds.push(OverlayDrawCmd::PushClipRounded {
        x: (icx - cw * 0.5 - sb.x) * scale + slide[0],
        y: (icy - ch * 0.5 - sb.y) * scale + slide[1],
        w: cw * scale,
        h: ch * scale,
        radius: theme.corner_radius * scale,
    });
    crate::dock_indicators::push_styled_indicators(
        cur_frame, theme, scale, dim_alpha, time_sec, slide, guard, &mut cmds,
    );
    if guard.config.audio_reactive_dock && guard.audio_peak > 0.015 {
        push_audio_horizon_bars(
            cur_frame, theme, scale, dim_alpha, time_sec, slide, guard, &mut cmds,
        );
    }
    cmds.push(OverlayDrawCmd::PopClip);
    // Draw click effects unclipped above the capsule so magnified/lifted icons never get sliced flat.
    for rip in &guard.click_ripples {
        push_click_fx(rip, sb.x, sb.y, scale, dim_alpha, slide, &mut cmds);
    }
    overlay.draw_on_surface(&surface, &cmds);
}

fn push_click_fx(
    rip: &ClickRipple,
    sb_x: f32,
    sb_y: f32,
    scale: f32,
    dim_alpha: f32,
    slide: [f32; 2],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let t = (rip.age_sec / 0.48).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    let fade = (1.0 - t).powf(1.55) * dim_alpha;
    let cx = (rip.x_dip - sb_x) * scale + slide[0];
    let cy = (rip.y_dip - sb_y) * scale + slide[1];
    let c = rip.color;

    match rip.style {
        ClickFxStyle::Ripple => {
            let r1 = (18.0 + ease * 24.0) * scale;
            let r2 = (13.0 + ease * 16.0) * scale;
            cmds.extend([
                OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: r1 * 1.15,
                    color: [c[0], c[1], c[2], 0.24 * fade],
                },
                OverlayDrawCmd::StrokeCircle {
                    cx,
                    cy,
                    r: r1,
                    width: (1.5 * (1.0 - t * 0.65)) * scale,
                    color: [1.0, 1.0, 1.0, 0.72 * fade],
                },
                OverlayDrawCmd::StrokeCircle {
                    cx,
                    cy,
                    r: r2,
                    width: (1.1 * (1.0 - t * 0.55)) * scale,
                    color: [c[0], c[1], c[2], 0.58 * fade],
                },
            ]);
        }
        ClickFxStyle::PulseGlow => {
            let r = (22.0 + ease * 26.0) * scale;
            cmds.extend([
                OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: r * 1.35,
                    color: [c[0], c[1], c[2], 0.52 * fade],
                },
                OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: r * 0.78,
                    color: [1.0, 1.0, 1.0, 0.36 * fade],
                },
            ]);
        }
        ClickFxStyle::SparkBurst => {
            let count = 12_usize;
            cmds.push(OverlayDrawCmd::RadialGlow {
                cx,
                cy,
                r: (20.0 + ease * 16.0) * scale,
                color: [c[0], c[1], c[2], 0.30 * fade],
            });
            for i in 0..count {
                let ang = (i as f32 / count as f32) * std::f32::consts::TAU + 0.12;
                let inner = (19.0 + ease * 12.0) * scale;
                let outer = (24.0 + ease * 21.0) * scale;
                let col = if i % 2 == 0 {
                    [1.0, 1.0, 1.0, 0.88 * fade]
                } else {
                    [c[0], c[1], c[2], 0.82 * fade]
                };
                cmds.push(OverlayDrawCmd::Line {
                    x1: cx + ang.cos() * inner,
                    y1: cy + ang.sin() * inner,
                    x2: cx + ang.cos() * outer,
                    y2: cy + ang.sin() * outer,
                    width: (1.5 * (1.0 - t * 0.7)) * scale,
                    color: col,
                });
            }
        }
        ClickFxStyle::Off => {}
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn push_audio_horizon_bars(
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
    let peak = guard.audio_peak.clamp(0.0, 1.0);
    let horizontal = matches!(
        guard.config.position,
        DockPosition::Bottom | DockPosition::Top
    );
    let span = guard.island_width_spring.value.max(if horizontal {
        island.width
    } else {
        island.height
    });
    let bars = 22_usize;
    let ac = if guard.config.glow_color_mode == GlowColorMode::Custom {
        guard.config.glow_custom_color
    } else {
        [
            theme.accent_color[0],
            theme.accent_color[1],
            theme.accent_color[2],
        ]
    };
    let usable = (span - 40.0).max(48.0) * scale;
    let bar_t = (usable / bars as f32 * 0.56).max(3.0 * scale);
    let pitch = usable / bars as f32;

    if horizontal {
        let cx = (island.x + island.width * 0.5 - sb.x) * scale + slide[0];
        let edge_y = match guard.config.position {
            DockPosition::Bottom => (island.y + island.height - 2.0 - sb.y) * scale + slide[1],
            _ => (island.y + 2.0 - sb.y) * scale + slide[1],
        };
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: cx - usable * 0.52,
            y: edge_y - (4.0 + peak * 7.0) * scale,
            w: usable * 1.04,
            h: (8.0 + peak * 14.0) * scale,
            radius: 7.0 * scale,
            fill: [ac[0], ac[1], ac[2], (0.14 + peak * 0.34) * dim_alpha],
            border: [0.0; 4],
        });
        for i in 0..bars {
            let norm = (i as f32 / (bars - 1) as f32) * 2.0 - 1.0;
            let env = (1.0 - norm * norm * 0.62).max(0.24);
            let w1 = (time_sec * 9.2 + i as f32 * 0.72).sin().abs();
            let w2 = (time_sec * 5.8 - i as f32 * 0.45).cos().abs();
            let h = (2.6 + peak * 18.0 * env * (0.45 + 0.35 * w1 + 0.25 * w2)) * scale;
            let bx = cx - usable * 0.5 + (i as f32 + 0.5) * pitch - bar_t * 0.5;
            let by = if guard.config.position == DockPosition::Bottom {
                edge_y - h
            } else {
                edge_y
            };
            let mix = i as f32 / (bars - 1) as f32;
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: bx,
                y: by,
                w: bar_t,
                h,
                radius: bar_t * 0.5,
                fill: [
                    ac[0] * (1.0 - mix * 0.28) + 0.96 * mix * 0.28,
                    ac[1] * (1.0 - mix * 0.16) + 0.62 * mix * 0.16,
                    ac[2] * (1.0 - mix * 0.08) + 1.00 * mix * 0.08,
                    (0.42 + peak * 0.56) * env * dim_alpha,
                ],
                border: [0.0; 4],
            });
        }
    } else {
        let cy = (island.y + island.height * 0.5 - sb.y) * scale + slide[1];
        let edge_x = match guard.config.position {
            DockPosition::Left => (island.x + 2.0 - sb.x) * scale + slide[0],
            _ => (island.x + island.width - 2.0 - sb.x) * scale + slide[0],
        };
        for i in 0..bars {
            let norm = (i as f32 / (bars - 1) as f32) * 2.0 - 1.0;
            let env = (1.0 - norm * norm * 0.62).max(0.24);
            let w1 = (time_sec * 9.0 + i as f32 * 0.7).sin().abs();
            let w = (2.6 + peak * 16.0 * env * (0.45 + 0.55 * w1)) * scale;
            let by = cy - usable * 0.5 + (i as f32 + 0.5) * pitch - bar_t * 0.5;
            let bx = if guard.config.position == DockPosition::Left {
                edge_x
            } else {
                edge_x - w
            };
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: bx,
                y: by,
                w,
                h: bar_t,
                radius: bar_t * 0.5,
                fill: [ac[0], ac[1], ac[2], (0.42 + peak * 0.56) * env * dim_alpha],
                border: [0.0; 4],
            });
        }
    }
}
