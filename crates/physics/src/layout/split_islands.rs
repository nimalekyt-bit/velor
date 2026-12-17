use core_types::{DipRect, DisplayAspect, DockPosition};

use crate::layout::{LayoutFrame, LayoutInput, LayoutItemRect, adaptive_icon_size};
use crate::magnification::compute_magnification;

#[must_use]
pub fn compute(input: LayoutInput<'_>) -> LayoutFrame {
    let (logical_w, logical_h) = input.monitor.logical_size();
    let max_span = match input.monitor.aspect() {
        DisplayAspect::Ultrawide | DisplayAspect::SuperUltrawide => {
            logical_w.min(input.max_content_width_ultrawide)
        }
        _ => logical_w - 24.0,
    };

    let icon_size = adaptive_icon_size(
        (max_span - 280.0).max(120.0),
        input.item_count,
        input.icon_size_dip.min(42.0),
        input.spacing_dip,
    );

    let island_h = icon_size + 20.0;
    let margin = 10.0;
    let y = match input.position {
        DockPosition::Top => margin,
        _ => logical_h - island_h - margin,
    };

    let slots = compute_magnification(
        input.item_count,
        icon_size,
        input.spacing_dip,
        input.cursor_local_dip.map(|(x, _)| x - logical_w * 0.5),
        input.magnification_scale.min(1.25),
        input.magnification_radius_dip,
    );

    let center_w = slots
        .last()
        .zip(slots.first())
        .map(|(l, f)| (l.offset_along_axis - f.offset_along_axis) + icon_size + 24.0)
        .unwrap_or(120.0);

    let side_w = 120.0;
    let zone_left_x = ((logical_w - max_span) * 0.5).max(12.0);
    let zone_right_x = logical_w - zone_left_x - side_w;

    let left_island = DipRect::new(zone_left_x, y, side_w, island_h);
    let center_island = DipRect::new((logical_w - center_w) * 0.5, y, center_w, island_h);
    let right_island = DipRect::new(zone_right_x, y, side_w, island_h);

    let items = slots
        .into_iter()
        .enumerate()
        .map(|(index, slot)| {
            let sz = icon_size * slot.scale;
            LayoutItemRect {
                index,
                rect: DipRect::new(
                    logical_w * 0.5 + slot.offset_along_axis - sz * 0.5,
                    y + (island_h - sz) * 0.5,
                    sz,
                    sz,
                ),
                scale: slot.scale,
            }
        })
        .collect();

    LayoutFrame {
        surface_bounds: DipRect::new(0.0, y, logical_w, island_h),
        islands: vec![left_island, center_island, right_island],
        items,
        effective_icon_size: icon_size,
    }
}
