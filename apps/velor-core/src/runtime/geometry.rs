use super::*;
pub(super) fn compute_initial_geometry(
    state: &Arc<Mutex<VelorAppState>>,
) -> (MonitorInfo, PhysicalRect, LayoutFrame) {
    let guard = state.lock().expect("state lock");
    let mon = guard
        .monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| guard.monitors.first())
        .cloned()
        .expect("at least one monitor present");
    let frame = build_layout_frame(&mon, &guard);
    let abs_rect = crate::device_recovery::frame_to_abs_rect(&mon, &frame);
    (mon, abs_rect, frame)
}
