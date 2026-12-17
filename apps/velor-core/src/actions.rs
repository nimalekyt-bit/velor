use physics::hit_test_items;
use physics::layout::LayoutFrame;

use crate::state::VelorAppState;

pub fn handle_left_click(state: &mut VelorAppState, frame: &LayoutFrame, x_dip: f32, y_dip: f32) {
    let cursor = core_types::Point::new(x_dip, y_dip);
    if let Some(idx) = hit_test_items(&frame.items, cursor)
        && let Some(app) = state.apps.get(idx)
        && let Some(hwnd) = app.primary_hwnd
    {
        state
            .flight
            .record("action", format!("activate {}", app.title));
        win_platform::window_tracker::activate_or_toggle_window(hwnd);
    }
}
