use core_types::{DipRect, DockPosition};

use crate::layout::{LayoutFrame, LayoutInput, floating_dock};

#[must_use]
pub fn compute(input: LayoutInput<'_>) -> LayoutFrame {
    let mut dock_input = input;
    dock_input.position = DockPosition::Bottom;
    let mut frame = floating_dock::compute(dock_input);
    let (logical_w, _) = input.monitor.logical_size();
    let top_bar = DipRect::new(0.0, 0.0, logical_w, 28.0);
    frame.islands.insert(0, top_bar);
    frame
}
