use core_types::{DipRect, DockPosition};

use crate::layout::{LayoutFrame, LayoutInput, LayoutItemRect, adaptive_icon_size};
use crate::magnification::{MagnifiedSlot, compute_magnification};

#[must_use]
pub fn compute(input: LayoutInput<'_>) -> LayoutFrame {
    let (logical_w, logical_h) = input.monitor.logical_size();
    let horizontal = matches!(input.position, DockPosition::Bottom | DockPosition::Top);
    let available = if horizontal { logical_w } else { logical_h };

    let icon_size = adaptive_icon_size(
        available,
        input.item_count,
        input.icon_size_dip,
        input.spacing_dip,
    );
    let cursor_axis = input.cursor_local_dip.map(|(x, y)| {
        if horizontal {
            x - logical_w * 0.5
        } else {
            y - logical_h * 0.5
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

    let padding = 14.0;
    let span = compute_span(&slots, icon_size, padding);
    let thickness = icon_size + padding * 2.0;
    let island = compute_island_rect(input.position, logical_w, logical_h, span, thickness);
    let items = build_item_rects(
        &slots,
        input.position,
        logical_w,
        logical_h,
        island,
        icon_size,
        thickness,
    );

    LayoutFrame {
        surface_bounds: island,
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

fn compute_island_rect(
    position: DockPosition,
    logical_w: f32,
    logical_h: f32,
    span: f32,
    thickness: f32,
) -> DipRect {
    let margin = 12.0;
    match position {
        DockPosition::Bottom => DipRect::new(
            (logical_w - span) * 0.5,
            logical_h - thickness - margin,
            span,
            thickness,
        ),
        DockPosition::Top => DipRect::new((logical_w - span) * 0.5, margin, span, thickness),
        DockPosition::Left => DipRect::new(margin, (logical_h - span) * 0.5, thickness, span),
        DockPosition::Right => DipRect::new(
            logical_w - thickness - margin,
            (logical_h - span) * 0.5,
            thickness,
            span,
        ),
    }
}

fn build_item_rects(
    slots: &[MagnifiedSlot],
    position: DockPosition,
    logical_w: f32,
    logical_h: f32,
    island: DipRect,
    icon_size: f32,
    thickness: f32,
) -> Vec<LayoutItemRect> {
    slots
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            let sz = icon_size * slot.scale;
            let base_pad = (thickness - icon_size) * 0.5;
            let rect = match position {
                DockPosition::Bottom => DipRect::new(
                    logical_w * 0.5 + slot.offset_along_axis - sz * 0.5,
                    island.y + base_pad - slot.lift - (sz - icon_size),
                    sz,
                    sz,
                ),
                DockPosition::Top => DipRect::new(
                    logical_w * 0.5 + slot.offset_along_axis - sz * 0.5,
                    island.y + base_pad + slot.lift,
                    sz,
                    sz,
                ),
                DockPosition::Left => DipRect::new(
                    island.x + base_pad + slot.lift,
                    logical_h * 0.5 + slot.offset_along_axis - sz * 0.5,
                    sz,
                    sz,
                ),
                DockPosition::Right => DipRect::new(
                    island.x + base_pad - slot.lift - (sz - icon_size),
                    logical_h * 0.5 + slot.offset_along_axis - sz * 0.5,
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
