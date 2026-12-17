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
    let content_w = match input.monitor.aspect() {
        DisplayAspect::Ultrawide | DisplayAspect::SuperUltrawide => {
            area.width.min(input.max_content_width_ultrawide)
        }
        _ => area.width,
    };

    let icon_size = adaptive_icon_size(
        content_w,
        input.item_count,
        input.icon_size_dip.min(40.0),
        input.spacing_dip,
    );
    let bar_h = icon_size + 16.0;
    let y = match input.position {
        DockPosition::Top => area.y,
        _ => area.y + area.height - bar_h,
    };

    let bar = DipRect::new(area.x, y, area.width, bar_h);
    let center_x = area.x + area.width * 0.5;
    let slots = compute_magnification(
        input.item_count,
        icon_size,
        input.spacing_dip,
        input.cursor_local_dip.map(|(x, _)| x - center_x),
        input.magnification_scale.min(1.2),
        input.magnification_radius_dip,
    );

    let items = slots
        .into_iter()
        .enumerate()
        .map(|(index, slot)| {
            let sz = icon_size * slot.scale;
            LayoutItemRect {
                index,
                rect: DipRect::new(
                    center_x + slot.offset_along_axis - sz * 0.5,
                    y + (bar_h - sz) * 0.5,
                    sz,
                    sz,
                ),
                scale: slot.scale,
            }
        })
        .collect();

    LayoutFrame {
        surface_bounds: bar,
        islands: vec![bar],
        items,
        effective_icon_size: icon_size,
    }
}
