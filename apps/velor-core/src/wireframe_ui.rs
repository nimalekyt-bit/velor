use physics::layout::LayoutFrame;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::frame_render::{RenderContext, main_dock_island};
use crate::state::VelorAppState;

pub fn draw_wireframe_overlay(
    cur_frame: &LayoutFrame,
    scale: f32,
    guard: &mut VelorAppState,
    rctx: &RenderContext,
) {
    let dirty = rctx.capture.as_ref().map_or(0, |c| c.last_dirty_rects);
    guard.wireframe.surface_bounds = cur_frame.surface_bounds;
    guard.wireframe.item_bounds = cur_frame.items.iter().map(|i| i.rect).collect();
    guard.wireframe.dirty_rects_count = dirty;

    if !guard.wireframe.enabled {
        return;
    }
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };

    let sb = cur_frame.surface_bounds;
    let island = main_dock_island(cur_frame, guard.config.layout);
    let (sw, sh) = rctx.dcomp.size();
    let cyan = [0.0, 0.92, 1.0, 0.92];
    let mut cmds = Vec::with_capacity(cur_frame.items.len() * 3 + 10);

    cmds.push(OverlayDrawCmd::RoundedPill {
        x: 1.0,
        y: 1.0,
        w: (sw as f32 - 2.0).max(1.0),
        h: (sh as f32 - 2.0).max(1.0),
        radius: 2.0,
        fill: [0.0; 4],
        border: [0.0, 0.92, 1.0, 0.45],
    });
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: (island.x - sb.x) * scale,
        y: (island.y - sb.y) * scale,
        w: island.width * scale,
        h: island.height * scale,
        radius: 14.0 * scale,
        fill: [0.0, 0.92, 1.0, 0.06],
        border: cyan,
    });
    push_wireframe_items_and_cursor(cur_frame, scale, guard.cursor_local_dip, &mut cmds);
    push_wireframe_telemetry_badge(
        sw as f32,
        scale,
        dirty,
        cur_frame.items.len(),
        guard,
        rctx,
        cyan,
        &mut cmds,
    );
    overlay.draw_on_surface(&surface, &cmds);
}

fn push_wireframe_items_and_cursor(
    cur_frame: &LayoutFrame,
    scale: f32,
    cursor_dip: Option<(f32, f32)>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let sb = cur_frame.surface_bounds;
    let mag = [1.0, 0.28, 0.78, 0.88];
    for (idx, item) in cur_frame.items.iter().enumerate() {
        let rx = (item.rect.x - sb.x) * scale;
        let ry = (item.rect.y - sb.y) * scale;
        let rw = item.rect.width * scale;
        let rh = item.rect.height * scale;
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: rx,
                y: ry,
                w: rw,
                h: rh,
                radius: 4.0 * scale,
                fill: [1.0, 0.28, 0.78, 0.07],
                border: mag,
            },
            OverlayDrawCmd::Text {
                text: format!("{}", idx + 1),
                x: rx,
                y: ry,
                w: rw,
                h: 14.0 * scale,
                color: [1.0, 0.96, 0.45, 0.98],
                size_px: 10.0 * scale,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
    if let Some((cx, cy)) = cursor_dip {
        let (px, py, r) = ((cx - sb.x) * scale, (cy - sb.y) * scale, 8.0 * scale);
        cmds.extend([
            OverlayDrawCmd::Line {
                x1: px - r,
                y1: py,
                x2: px + r,
                y2: py,
                width: 1.5,
                color: [1.0, 0.92, 0.2, 0.95],
            },
            OverlayDrawCmd::Line {
                x1: px,
                y1: py - r,
                x2: px,
                y2: py + r,
                width: 1.5,
                color: [1.0, 0.92, 0.2, 0.95],
            },
        ]);
    }
}

#[allow(clippy::too_many_arguments)]
fn push_wireframe_telemetry_badge(
    sw: f32,
    scale: f32,
    dirty: usize,
    item_count: usize,
    guard: &VelorAppState,
    rctx: &RenderContext,
    cyan: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let hdr = if rctx.hdr_info.is_hdr { "HDR" } else { "SDR" };
    let label = format!(
        "WF | {:.0} FPS | {:.1} ms | {} | OLED {:.1},{:.1} | {} items | dirty {}",
        guard.fps_estimate,
        guard.gpu_frame_ms,
        hdr,
        guard.oled_care.shift_x_px,
        guard.oled_care.shift_y_px,
        item_count,
        dirty
    );
    let badge_w = ((label.len() as f32 * 6.5 + 16.0) * scale.max(0.8)).min(sw - 8.0);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 4.0 * scale,
            y: 3.0 * scale,
            w: badge_w,
            h: 18.0 * scale,
            radius: 5.0 * scale,
            fill: [0.02, 0.04, 0.08, 0.86],
            border: cyan,
        },
        OverlayDrawCmd::Text {
            text: label,
            x: 10.0 * scale,
            y: 3.0 * scale,
            w: (badge_w - 12.0).max(20.0),
            h: 18.0 * scale,
            color: cyan,
            size_px: 10.0 * scale,
            bold: true,
            align: OverlayTextAlign::Left,
        },
    ]);
}
