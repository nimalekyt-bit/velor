use physics::hit_test_items;
use physics::layout::LayoutFrame;
use std::path::Path;

use crate::state::VelorAppState;

pub fn handle_left_down(state: &mut VelorAppState, frame: &LayoutFrame, x_dip: f32, y_dip: f32) {
    let cursor = core_types::Point::new(x_dip, y_dip);
    state.pressed_index = hit_test_items(&frame.items, cursor);
}

pub fn handle_left_click(state: &mut VelorAppState, frame: &LayoutFrame, x_dip: f32, y_dip: f32) {
    state.pressed_index = None;
    let cursor = core_types::Point::new(x_dip, y_dip);
    if let Some(idx) = hit_test_items(&frame.items, cursor)
        && let Some(app) = state.apps.get(idx).cloned()
    {
        if let Some(hwnd) = app.primary_hwnd {
            state
                .flight
                .record("action", format!("activate {}", app.title));
            win_platform::window_tracker::activate_or_toggle_window(hwnd);
        } else if win_platform::window_tracker::launch_app(&app.exe_path) {
            state
                .flight
                .record("action", format!("launch {}", app.title));
            state.trigger_launch_bounce(idx);
        }
    }
}

pub fn handle_middle_click(state: &mut VelorAppState, frame: &LayoutFrame, x_dip: f32, y_dip: f32) {
    let cursor = core_types::Point::new(x_dip, y_dip);
    if let Some(idx) = hit_test_items(&frame.items, cursor)
        && let Some(app) = state.apps.get(idx).cloned()
        && win_platform::window_tracker::launch_app(&app.exe_path)
    {
        state
            .flight
            .record("action", format!("new instance {}", app.title));
        state.trigger_launch_bounce(idx);
    }
}

pub fn handle_files_dropped(state: &mut VelorAppState, raw_paths: &[String]) -> bool {
    let mut added = false;
    for raw in raw_paths {
        let p = Path::new(raw);
        let resolved = if win_platform::icons::lnk_resolver::is_shortcut_file(p) {
            win_platform::icons::lnk_resolver::resolve_shortcut_target(p)
        } else {
            Some(raw.clone())
        };
        let Some(target) = resolved else {
            continue;
        };
        let target_path = Path::new(&target);
        let is_exe = target_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if !is_exe || !target_path.exists() {
            continue;
        }
        let key = target.to_lowercase();
        let already = state
            .config
            .pinned_apps
            .iter()
            .any(|existing| existing.to_lowercase() == key);
        if !already {
            state.config.pinned_apps.push(target);
            added = true;
        }
    }
    if added {
        state.config_dirty = true;
        state.refresh_apps();
    }
    added
}
