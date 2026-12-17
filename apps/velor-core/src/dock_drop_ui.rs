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

    if matches!(guard.config.position, DockPosition::Bottom) {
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

pub fn draw_dock_tooltip(
    hovered_tip: Option<(String, [f32; 2])>,
    theme: &ThemeConfig,
    scale: f32,
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let Some((label, [cx, top_y])) = hovered_tip else {
        return;
    };
    let alpha = guard.tooltip_alpha.value.clamp(0.0, 1.0);
    if alpha < 0.04 || !matches!(guard.config.position, DockPosition::Bottom) {
        return;
    }
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };
    let (sw, _) = rctx.dcomp.size();
    let chars = label.chars().take(28).count() as f32;
    let w = (chars * 7.6 + 24.0).clamp(64.0, 230.0) * scale;
    let h = 25.0 * scale;
    let x = (cx - w * 0.5).clamp(6.0 * scale, (sw as f32 - w - 6.0 * scale).max(6.0));
    let y = (top_y - h - 10.0 * scale).max(2.0);
    let dark = theme.tint_color[0] < 0.45;
    let fill = if dark {
        [0.09, 0.11, 0.16, 0.86 * alpha]
    } else {
        [0.95, 0.96, 0.99, 0.90 * alpha]
    };
    let text_col = if dark {
        [0.96, 0.97, 1.0, alpha]
    } else {
        [0.08, 0.09, 0.12, alpha]
    };
    let cmds = [
        OverlayDrawCmd::RoundedPill {
            x,
            y,
            w,
            h,
            radius: 8.0 * scale,
            fill,
            border: [
                theme.rim_color[0],
                theme.rim_color[1],
                theme.rim_color[2],
                0.42 * alpha,
            ],
        },
        OverlayDrawCmd::Text {
            text: label,
            x: x + 8.0 * scale,
            y,
            w: w - 16.0 * scale,
            h,
            color: text_col,
            size_px: 12.5 * scale,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ];
    overlay.draw_on_surface(&surface, &cmds);
}
