use config::ThemeConfig;
use core_types::DockPosition;
use physics::layout::LayoutFrame;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::frame_render::{RenderContext, main_dock_island};
use crate::state::VelorAppState;

pub fn draw_external_drop_overlay(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let alpha = guard.external_drag_gap.value.clamp(0.0, 1.0);
    if alpha <= 0.02 {
        return;
    }
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };

    let island = main_dock_island(cur_frame, guard.config.layout);
    let sb = cur_frame.surface_bounds;
    let base = cur_frame.effective_icon_size;
    let axis = guard.external_drag_axis_dip.value;
    let box_sz = base * (0.86 + 0.14 * alpha);

    let (x_dip, y_dip) = match guard.config.position {
        DockPosition::Bottom | DockPosition::Top => {
            (axis - box_sz * 0.5, island.y + 10.0 + (base - box_sz) * 0.5)
        }
        DockPosition::Left | DockPosition::Right => {
            (island.x + 10.0 + (base - box_sz) * 0.5, axis - box_sz * 0.5)
        }
    };

    let px = (x_dip - sb.x) * scale;
    let py = (y_dip - sb.y) * scale;
    let sz_px = box_sz * scale;
    let ac = theme.accent_color;
    let mut cmds = vec![
        OverlayDrawCmd::RoundedPill {
            x: px,
            y: py,
            w: sz_px,
            h: sz_px,
            radius: 13.0 * scale,
            fill: [ac[0], ac[1], ac[2], 0.22 * alpha],
            border: [ac[0], ac[1], ac[2], 0.88 * alpha],
        },
        OverlayDrawCmd::Line {
            x1: px + sz_px * 0.30,
            y1: py + sz_px * 0.50,
            x2: px + sz_px * 0.70,
            y2: py + sz_px * 0.50,
            width: 2.6 * scale,
            color: [0.95, 0.98, 1.0, 0.92 * alpha],
        },
        OverlayDrawCmd::Line {
            x1: px + sz_px * 0.50,
            y1: py + sz_px * 0.30,
            x2: px + sz_px * 0.50,
            y2: py + sz_px * 0.70,
            width: 2.6 * scale,
            color: [0.95, 0.98, 1.0, 0.92 * alpha],
        },
    ];

    if matches!(
        guard.config.position,
        DockPosition::Bottom | DockPosition::Top
    ) {
        let (sw, _) = rctx.dcomp.size();
        push_drop_hint_pill(
            &guard.drop_hint_label,
            px + sz_px * 0.5,
            py,
            sw as f32,
            scale,
            alpha,
            ac,
            &mut cmds,
        );
    }
    overlay.draw_on_surface(&surface, &cmds);
}

#[allow(clippy::too_many_arguments)]
fn push_drop_hint_pill(
    label: &str,
    cx: f32,
    slot_top_y: f32,
    sw: f32,
    scale: f32,
    alpha: f32,
    ac: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let w = (label.chars().count() as f32 * 7.8 + 26.0).clamp(110.0, 210.0) * scale;
    let h = 25.0 * scale;
    let tx = (cx - w * 0.5).clamp(6.0 * scale, (sw - w - 6.0 * scale).max(6.0));
    let ty = (slot_top_y - h - 10.0 * scale).max(2.0);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: tx,
            y: ty,
            w,
            h,
            radius: 8.5 * scale,
            fill: [
                ac[0] * 0.45 + 0.06,
                ac[1] * 0.45 + 0.09,
                ac[2] * 0.55 + 0.14,
                0.90 * alpha,
            ],
            border: [1.0, 1.0, 1.0, 0.36 * alpha],
        },
        OverlayDrawCmd::Text {
            text: label.to_owned(),
            x: tx + 8.0 * scale,
            y: ty,
            w: w - 16.0 * scale,
            h,
            color: [0.98, 0.99, 1.0, alpha],
            size_px: 12.2 * scale,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ]);
}

pub fn compute_dock_motion(
    dt: f32,
    island: core_types::DipRect,
    scale: f32,
    guard: &mut VelorAppState,
) -> ([f32; 2], f32, f32) {
    let is_idle = guard.cursor_local_dip.is_none() && !guard.external_drag_active;
    guard.oled_care.tick(
        dt,
        guard.config.display.oled_care_enabled,
        is_idle,
        guard.config.display.oled_idle_dim,
        guard.config.display.oled_pixel_shift_px,
    );
    let (mut slide, capsule_scale_k, mut dim_alpha) = crate::glow_style::compute_dock_hide_motion(
        guard.hide_spring.value,
        island,
        guard.config.position,
        scale,
    );
    slide[0] += guard.oled_care.shift_x_px * scale;
    slide[1] += guard.oled_care.shift_y_px * scale;
    dim_alpha *= guard.oled_care.dim_factor;
    (slide, capsule_scale_k, dim_alpha)
}

pub fn sync_tooltip_target(
    guard: &mut VelorAppState,
    hovered_tip: &Option<(String, [f32; 2])>,
    scale: f32,
    overlay: Option<&render_engine::D2DOverlayRenderer>,
) {
    if let Some((label, anchor)) = hovered_tip {
        let measured = overlay
            .and_then(|ov| ov.measure_text_width(label, 12.5 * scale, true))
            .map(|w| w + 28.0 * scale);
        let target_w = measured
            .unwrap_or_else(|| (label.chars().take(28).count() as f32 * 7.6 + 26.0) * scale)
            .clamp(68.0 * scale, 260.0 * scale);
        guard.tooltip_label.clone_from(label);
        if !guard.tooltip_init {
            guard.tooltip_x = physics::Spring::new(anchor[0]);
            guard.tooltip_y = physics::Spring::new(anchor[1]);
            guard.tooltip_w = physics::Spring::new(target_w);
            guard.tooltip_init = true;
        } else {
            guard.tooltip_x.set_target(anchor[0]);
            guard.tooltip_y.set_target(anchor[1]);
            guard.tooltip_w.set_target(target_w);
        }
    }
}

pub fn draw_dock_tooltip(
    theme: &ThemeConfig,
    scale: f32,
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let alpha = guard.tooltip_alpha.value.clamp(0.0, 1.0);
    if !guard.tooltip_init || guard.tooltip_label.is_empty() || alpha < 0.03 {
        return;
    }
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };
    let (sw, sh) = rctx.dcomp.size();
    let w = guard.tooltip_w.value.max(68.0 * scale);
    let h = 26.0 * scale;
    let (x, y) = compute_tooltip_rect(
        guard.config.position,
        guard.tooltip_x.value,
        guard.tooltip_y.value,
        w,
        h,
        sw as f32,
        sh as f32,
        scale,
        alpha,
    );
    let cmds = build_tooltip_cmds(
        theme,
        guard.config.position,
        &guard.tooltip_label,
        guard.tooltip_x.value,
        [x, y, w, h],
        scale,
        alpha,
    );
    overlay.draw_on_surface(&surface, &cmds);
}

pub fn draw_dock_badges(badges: &[(f32, f32, u32)], scale: f32, alpha: f32, rctx: &RenderContext) {
    if badges.is_empty() || alpha < 0.04 {
        return;
    }
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };
    let mut cmds = Vec::with_capacity(badges.len() * 3);
    for &(rx, ry, count) in badges {
        let label = if count > 99 {
            "99+".to_owned()
        } else {
            count.to_string()
        };
        let h = 18.0 * scale;
        let w = (10.0 + label.len() as f32 * 6.8).max(18.0) * scale;
        let x = rx - w * 0.72;
        let y = ry - h * 0.16;
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: x - 1.0 * scale,
                y: y + 1.8 * scale,
                w: w + 2.0 * scale,
                h: h + 0.8 * scale,
                radius: (h + 0.8 * scale) * 0.5,
                fill: [0.0, 0.0, 0.0, 0.36 * alpha],
                border: [0.0; 4],
            },
            OverlayDrawCmd::RoundedPill {
                x,
                y,
                w,
                h,
                radius: h * 0.5,
                fill: [1.0, 0.23, 0.19, 0.96 * alpha],
                border: [1.0, 1.0, 1.0, 0.72 * alpha],
            },
            OverlayDrawCmd::Text {
                text: label,
                x,
                y: y - 0.5 * scale,
                w,
                h,
                color: [1.0, 1.0, 1.0, alpha],
                size_px: 10.6 * scale,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
    overlay.draw_on_surface(&surface, &cmds);
}

fn build_tooltip_cmds(
    theme: &ThemeConfig,
    pos: DockPosition,
    label: &str,
    ax: f32,
    rect: [f32; 4],
    scale: f32,
    alpha: f32,
) -> Vec<OverlayDrawCmd> {
    let [x, y, w, h] = rect;
    let dark = theme.tint_color[0] < 0.45;
    let fill = if dark {
        [0.08, 0.10, 0.16, 0.88 * alpha]
    } else {
        [0.96, 0.97, 1.0, 0.92 * alpha]
    };
    let text_col = if dark {
        [0.97, 0.98, 1.0, alpha]
    } else {
        [0.08, 0.09, 0.13, alpha]
    };
    let border = [
        theme.rim_color[0],
        theme.rim_color[1],
        theme.rim_color[2],
        0.46 * alpha,
    ];
    let mut cmds = vec![
        OverlayDrawCmd::RoundedPill {
            x: x - 1.5 * scale,
            y: y + 2.5 * scale,
            w: w + 3.0 * scale,
            h: h + 1.0 * scale,
            radius: 9.5 * scale,
            fill: [0.0, 0.0, 0.0, 0.34 * alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x,
            y,
            w,
            h,
            radius: 8.5 * scale,
            fill,
            border,
        },
        OverlayDrawCmd::Line {
            x1: x + 8.0 * scale,
            y1: y + 1.0 * scale,
            x2: x + w - 8.0 * scale,
            y2: y + 1.0 * scale,
            width: 1.0,
            color: [1.0, 1.0, 1.0, 0.24 * alpha],
        },
    ];
    push_tooltip_caret(pos, ax, x, y, w, h, scale, border, &mut cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: label.to_owned(),
        x: x + 8.0 * scale,
        y,
        w: w - 16.0 * scale,
        h,
        color: text_col,
        size_px: 12.5 * scale,
        bold: true,
        align: OverlayTextAlign::Center,
    });
    cmds
}

#[allow(clippy::too_many_arguments)]
fn compute_tooltip_rect(
    pos: DockPosition,
    ax: f32,
    ay: f32,
    w: f32,
    h: f32,
    sw: f32,
    sh: f32,
    scale: f32,
    alpha: f32,
) -> (f32, f32) {
    let lift = 5.0 * scale * (1.0 - alpha);
    let pad = 6.0 * scale;
    let gap = 11.0 * scale;
    let (x, y) = match pos {
        DockPosition::Bottom => (ax - w * 0.5, ay - h - gap + lift),
        DockPosition::Top => (ax - w * 0.5, ay + gap - lift),
        DockPosition::Left => (ax + gap - lift, ay - h * 0.5),
        DockPosition::Right => (ax - w - gap + lift, ay - h * 0.5),
    };
    (
        x.clamp(pad, (sw - w - pad).max(pad)),
        y.clamp(2.0, (sh - h - 2.0).max(2.0)),
    )
}

#[allow(clippy::too_many_arguments)]
fn push_tooltip_caret(
    pos: DockPosition,
    ax: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scale: f32,
    color: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let cx = ax.clamp(x + 12.0 * scale, x + w - 12.0 * scale);
    let hw = 4.5 * scale;
    let ch = 4.0 * scale;
    let (tip_y, base_y) = match pos {
        DockPosition::Bottom => (y + h + ch, y + h),
        DockPosition::Top => (y - ch, y),
        DockPosition::Left | DockPosition::Right => return,
    };
    cmds.extend([
        OverlayDrawCmd::Line {
            x1: cx - hw,
            y1: base_y,
            x2: cx,
            y2: tip_y,
            width: 1.4 * scale,
            color,
        },
        OverlayDrawCmd::Line {
            x1: cx + hw,
            y1: base_y,
            x2: cx,
            y2: tip_y,
            width: 1.4 * scale,
            color,
        },
    ]);
}
