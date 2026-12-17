use core_types::{DipRect, DisplayAspect, DockPosition};

use crate::layout::{LayoutFrame, LayoutInput, LayoutItemRect, adaptive_icon_size};
use crate::magnification::compute_magnification;

#[must_use]
pub fn compute(input: LayoutInput<'_>) -> LayoutFrame {
    let (logical_w, logical_h) = input.monitor.logical_size();
    let area = if input.use_work_area {
        input.monitor.work_area_logical()
    } else {
        DipRect::new(0.0, 0.0, logical_w, logical_h)
    };
    let max_span = match input.monitor.aspect() {
        DisplayAspect::Ultrawide | DisplayAspect::SuperUltrawide => {
            area.width.min(input.max_content_width_ultrawide)
        }
        _ => area.width - 24.0,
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
        DockPosition::Top => area.y + margin,
        _ => area.y + area.height - island_h - margin,
    };

    let center_x = area.x + area.width * 0.5;
    let slots = compute_magnification(
        input.item_count,
        icon_size,
        input.spacing_dip,
        input.cursor_local_dip.map(|(x, _)| x - center_x),
        input.magnification_scale.min(1.25),
        input.magnification_radius_dip,
    );

    let center_w = slots
        .last()
        .zip(slots.first())
        .map(|(l, f)| (l.offset_along_axis - f.offset_along_axis) + icon_size + 24.0)
        .unwrap_or(120.0);

    let side_w = 120.0;
    let zone_left_x = area.x + ((area.width - max_span) * 0.5).max(12.0);
    let zone_right_x = area.x + area.width - (zone_left_x - area.x) - side_w;

    let left_island = DipRect::new(zone_left_x, y, side_w, island_h);
    let center_island = DipRect::new(center_x - center_w * 0.5, y, center_w, island_h);
    let right_island = DipRect::new(zone_right_x, y, side_w, island_h);

    let items = slots
        .into_iter()
        .enumerate()
        .map(|(index, slot)| {
            let sz = icon_size * slot.scale;
            LayoutItemRect {
                index,
                rect: DipRect::new(
                    center_x + slot.offset_along_axis - sz * 0.5,
                    y + (island_h - sz) * 0.5,
                    sz,
                    sz,
                ),
                scale: slot.scale,
            }
        })
        .collect();

    LayoutFrame {
        surface_bounds: DipRect::new(area.x, (y - 16.0).max(0.0), area.width, island_h + 26.0),
        islands: vec![left_island, center_island, right_island],
        items,
        effective_icon_size: icon_size,
    }
}
