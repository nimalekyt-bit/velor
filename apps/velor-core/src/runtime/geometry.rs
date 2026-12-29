use super::*;
use std::sync::PoisonError;
pub(super) fn compute_initial_geometry(
    state: &Arc<Mutex<VelorAppState>>,
) -> Option<(MonitorInfo, PhysicalRect, LayoutFrame)> {
    let guard = state.lock().unwrap_or_else(PoisonError::into_inner);
    let mon = guard
        .monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| guard.monitors.first())
        .cloned()?;
    let frame = build_layout_frame(&mon, &guard);
    let abs_rect = crate::device_recovery::frame_to_abs_rect(&mon, &frame);
    Some((mon, abs_rect, frame))
}
