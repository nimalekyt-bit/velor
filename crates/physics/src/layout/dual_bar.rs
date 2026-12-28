use core_types::DipRect;

use crate::layout::{LayoutFrame, LayoutInput, floating_dock};

const TOP_BAR_H: f32 = 26.0;

#[must_use]
pub fn compute(input: LayoutInput<'_>) -> LayoutFrame {
    let area = if input.use_work_area {
        input.monitor.work_area_logical()
    } else {
        let (lw, lh) = input.monitor.logical_size();
        DipRect::new(0.0, 0.0, lw, lh)
    };
    // rcWork can already contain the bar reserved by Velor.
    let top = area.y.max(TOP_BAR_H);
    let dock_area = DipRect::new(
        area.x,
        top,
        area.width,
        (area.height + area.y - top).max(120.0),
    );
    let mut frame = floating_dock::compute_in_area(input, dock_area, top);
    let top_bar = DipRect::new(area.x, 0., area.width, TOP_BAR_H);
    frame.islands.insert(0, top_bar);
    frame
}
