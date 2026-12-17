use core_types::{DipRect, DockPosition};

use crate::layout::{LayoutFrame, LayoutInput, floating_dock};

#[must_use]
pub fn compute(input: LayoutInput<'_>) -> LayoutFrame {
    let mut dock_input = input;
    dock_input.position = DockPosition::Bottom;
    let mut frame = floating_dock::compute(dock_input);
    let area = if input.use_work_area {
        input.monitor.work_area_logical()
    } else {
        let (lw, lh) = input.monitor.logical_size();
        DipRect::new(0.0, 0.0, lw, lh)
    };
    let top_bar = DipRect::new(area.x, area.y, area.width, 28.0);
    frame.islands.insert(0, top_bar);
    frame
}
