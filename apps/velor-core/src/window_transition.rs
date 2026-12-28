//! One real window action per gesture. Animate the dock, never a duplicate window.
use crate::state::VelorAppState;
use core_types::{AppItem, WindowId, WindowState};
use std::time::{Duration, Instant};
use win_platform::window_tracker;

const DEBOUNCE: Duration = Duration::from_millis(1250);

fn is_pending(now: Instant, started: Instant) -> bool {
    now.saturating_duration_since(started) < DEBOUNCE
}

pub fn launch(state: &mut VelorAppState, app: &AppItem) -> bool {
    let now = Instant::now();
    state.launch_pending.retain(|_, t| is_pending(now, *t));
    if state.launch_pending.contains_key(&app.id) {
        return false;
    }
    if !window_tracker::launch_app(&app.exe_path) {
        return false;
    }
    state.launch_pending.insert(app.id.clone(), now);
    true
}

pub fn toggle(state: &mut VelorAppState, id: WindowId, app: &AppItem, idx: usize) {
    if !window_tracker::activate_or_toggle_app(id, &app.exe_path) {
        state.refresh_apps();
        return;
    }
    if let Some(b) = state.icon_bounce_y.get_mut(idx) {
        b.velocity = match app.state {
            WindowState::Focused => -92.,
            WindowState::Minimized => 225.,
            _ => 106.,
        };
    }
}

pub fn reconcile(state: &mut VelorAppState, apps: &[AppItem]) {
    for app in apps {
        if app.window_count > 0 {
            state.launch_pending.remove(&app.id);
        }
        if let Some(old) = state.apps.iter().find(|a| a.id == app.id)
            && old.window_count > app.window_count
            && let Some(i) = state.icon_ids.iter().position(|id| id == &app.id)
            && let Some(spring) = state.icon_bounce_y.get_mut(i)
        {
            spring.velocity = -82.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_is_debounced_only_until_ready_or_timeout() {
        let start = Instant::now();
        let mut pending = std::collections::HashMap::from([("browser", start)]);
        for (ms, active) in [(100, true), (1250, false)] {
            let now = start + Duration::from_millis(ms);
            pending.retain(|_, t| is_pending(now, *t));
            assert_eq!(pending.contains_key("browser"), active);
        }
    }
}
