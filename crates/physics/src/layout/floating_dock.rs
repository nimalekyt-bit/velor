use core_types::{DipRect, DockPosition};

use crate::layout::{LayoutFrame, LayoutInput, LayoutItemRect, adaptive_icon_size};
use crate::magnification::{MagnifiedSlot, compute_magnification};

#[must_use]
pub fn compute(input: LayoutInput<'_>) -> LayoutFrame {
    let (logical_w, logical_h) = input.monitor.logical_size();
    let area = if input.use_work_area {
        input.monitor.work_area_logical()
    } else {
        DipRect::new(0.0, 0.0, logical_w, logical_h)
    };
    compute_in_area(input, area, 0.0)
}

#[must_use]
pub(crate) fn compute_in_area(
    input: LayoutInput<'_>,
    area: DipRect,
    top_inset: f32,
) -> LayoutFrame {
    let (logical_w, logical_h) = input.monitor.logical_size();

    let horizontal = matches!(input.position, DockPosition::Bottom | DockPosition::Top);
    let available = if horizontal { area.width } else { area.height };

    let icon_size = adaptive_icon_size(
        available,
        input.item_count,
        input.icon_size_dip,
        input.spacing_dip,
    );
    let center_x = area.x + area.width * 0.5;
    let center_y = area.y + area.height * 0.5;
    let cursor_axis = input.cursor_local_dip.map(|(x, y)| {
        if horizontal {
            x - center_x
        } else {
            y - center_y
        }
    });

    let slots = compute_magnification(
        input.item_count,
        icon_size,
        input.spacing_dip,
        cursor_axis,
        input.magnification_scale,
        input.magnification_radius_dip,
    );

    let padding_x = 16.0;
    let padding_top = 10.0;
    let padding_bottom = 14.0;
    let span = compute_span(&slots, icon_size, padding_x);
    let max_span = compute_max_span(
        input.item_count,
        icon_size,
        input.spacing_dip,
        input.magnification_scale,
        input.magnification_radius_dip,
        padding_x,
    );
    let thickness = icon_size + padding_top + padding_bottom;
    let island = compute_island_rect(input.position, area, span, thickness);
    let max_island = compute_island_rect(input.position, area, max_span, thickness);
    let surface = compute_surface_with_headroom(
        input.position,
        max_island,
        icon_size,
        input.magnification_scale,
        logical_w,
        logical_h,
        top_inset,
    );
    let items = build_item_rects(
        &slots,
        input.position,
        center_x,
        center_y,
        island,
        icon_size,
        padding_top,
    );

    LayoutFrame {
        surface_bounds: surface,
        islands: vec![island],
        items,
        effective_icon_size: icon_size,
    }
}

fn compute_span(slots: &[MagnifiedSlot], icon_size: f32, padding: f32) -> f32 {
    slots
        .last()
        .zip(slots.first())
        .map(|(last, first)| {
            (last.offset_along_axis - first.offset_along_axis)
                + icon_size * (last.scale + first.scale) * 0.5
                + padding * 2.0
        })
        .unwrap_or(140.0)
}

fn compute_max_span(
    item_count: usize,
    icon_size: f32,
    spacing: f32,
    mag_scale: f32,
    mag_radius: f32,
    padding: f32,
) -> f32 {
    let slots_a = compute_magnification(
        item_count,
        icon_size,
        spacing,
        Some(0.0),
        mag_scale,
        mag_radius,
    );
    let slots_b = compute_magnification(
        item_count,
        icon_size,
        spacing,
        Some((icon_size + spacing) * 0.5),
        mag_scale,
        mag_radius,
    );
    let span_a = compute_span(&slots_a, icon_size, padding);
    let span_b = compute_span(&slots_b, icon_size, padding);
    span_a.max(span_b) + 8.0
}

fn compute_island_rect(
    position: DockPosition,
    area: DipRect,
    span: f32,
    thickness: f32,
) -> DipRect {
    let margin = 14.0;
    match position {
        DockPosition::Bottom => DipRect::new(
            area.x + (area.width - span) * 0.5,
            area.y + area.height - thickness - margin,
            span,
            thickness,
        ),
        DockPosition::Top => DipRect::new(
            area.x + (area.width - span) * 0.5,
            area.y + margin,
            span,
            thickness,
        ),
        DockPosition::Left => DipRect::new(
            area.x + margin,
            area.y + (area.height - span) * 0.5,
            thickness,
            span,
        ),
        DockPosition::Right => DipRect::new(
            area.x + area.width - thickness - margin,
            area.y + (area.height - span) * 0.5,
            thickness,
            span,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_surface_with_headroom(
    position: DockPosition,
    island: DipRect,
    icon_size: f32,
    mag_scale: f32,
    logical_w: f32,
    logical_h: f32,
    top_inset: f32,
) -> DipRect {
    let shadow_pad = 24.0;
    let lift_headroom = icon_size * (mag_scale - 1.0).max(0.0) + 58.0;
    let (pad_l, pad_t, pad_r, pad_b) = match position {
        DockPosition::Bottom => (shadow_pad, lift_headroom, shadow_pad, shadow_pad),
        DockPosition::Top => (shadow_pad, shadow_pad, shadow_pad, lift_headroom),
        DockPosition::Left => (shadow_pad, shadow_pad, lift_headroom, shadow_pad),
        DockPosition::Right => (lift_headroom, shadow_pad, shadow_pad, shadow_pad),
    };
    let x1 = (island.x - pad_l).max(0.0);
    let y1 = (island.y - pad_t).max(top_inset);
    let x2 = (island.x + island.width + pad_r).min(logical_w);
    let y2 = (island.y + island.height + pad_b).min(logical_h);
    DipRect::new(x1, y1, (x2 - x1).max(1.0), (y2 - y1).max(1.0))
}

fn build_item_rects(
    slots: &[MagnifiedSlot],
    position: DockPosition,
    center_x: f32,
    center_y: f32,
    island: DipRect,
    icon_size: f32,
    padding_top: f32,
) -> Vec<LayoutItemRect> {
    slots
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            let sz = icon_size * slot.scale;
            let rect = match position {
                DockPosition::Bottom => DipRect::new(
                    center_x + slot.offset_along_axis - sz * 0.5,
                    island.y + padding_top - slot.lift - (sz - icon_size),
                    sz,
                    sz,
                ),
                DockPosition::Top => DipRect::new(
                    center_x + slot.offset_along_axis - sz * 0.5,
                    island.y + padding_top + slot.lift,
                    sz,
                    sz,
                ),
                DockPosition::Left => DipRect::new(
                    island.x + padding_top + slot.lift,
                    center_y + slot.offset_along_axis - sz * 0.5,
                    sz,
                    sz,
                ),
                DockPosition::Right => DipRect::new(
                    island.x + padding_top - slot.lift - (sz - icon_size),
                    center_y + slot.offset_along_axis - sz * 0.5,
                    sz,
                    sz,
                ),
            };
            LayoutItemRect {
                index,
                rect,
                scale: slot.scale,
            }
        })
        .collect()
}
