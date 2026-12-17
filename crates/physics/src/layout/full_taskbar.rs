use core_types::{DipRect, DisplayAspect, DockPosition};

use crate::layout::{LayoutFrame, LayoutInput, LayoutItemRect, adaptive_icon_size};
use crate::magnification::compute_magnification;

#[must_use]
pub fn compute(input: LayoutInput<'_>) -> LayoutFrame {
    let (logical_w, logical_h) = input.monitor.logical_size();
    let content_w = match input.monitor.aspect() {
        DisplayAspect::Ultrawide | DisplayAspect::SuperUltrawide => {
            logical_w.min(input.max_content_width_ultrawide)
        }
        _ => logical_w,
    };

    let icon_size = adaptive_icon_size(
        content_w,
        input.item_count,
        input.icon_size_dip.min(40.0),
        input.spacing_dip,
    );
    let bar_h = icon_size + 16.0;
    let y = match input.position {
        DockPosition::Top => 0.0,
        _ => logical_h - bar_h,
    };

    let bar = DipRect::new(0.0, y, logical_w, bar_h);
    let slots = compute_magnification(
        input.item_count,
        icon_size,
        input.spacing_dip,
        input.cursor_local_dip.map(|(x, _)| x - logical_w * 0.5),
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
                    logical_w * 0.5 + slot.offset_along_axis - sz * 0.5,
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
