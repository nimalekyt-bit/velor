use core_types::{DockPosition, Point};
use physics::hit_test_items;
use physics::layout::LayoutFrame;
use std::path::Path;
use win_platform::window_host::HostWindow;

use crate::frame_render::main_dock_island;
use crate::state::VelorAppState;

pub fn activate_dock_slot(state: &mut VelorAppState, slot_1based: usize) -> bool {
    if slot_1based == 0 {
        return false;
    }
    let Some((idx, app)) = state
        .apps
        .iter()
        .enumerate()
        .filter(|(_, a)| !matches!(a.id.as_str(), "velor:recycle_bin" | "velor:stack_downloads"))
        .nth(slot_1based - 1)
        .map(|(i, a)| (i, a.clone()))
    else {
        return false;
    };
    if let Some(hwnd) = app.primary_hwnd {
        state.flight.record(
            "hotkey",
            format!("slot {slot_1based} activate {}", app.title),
        );
        win_platform::window_tracker::activate_or_toggle_app(hwnd, &app.exe_path);
        if let Some(b) = state.icon_bounce_y.get_mut(idx) {
            b.velocity = 115.0;
        }
        return true;
    }
    if win_platform::window_tracker::launch_app(&app.exe_path) {
        state
            .flight
            .record("hotkey", format!("slot {slot_1based} launch {}", app.title));
        state.trigger_launch_bounce(idx);
        return true;
    }
    false
}

#[must_use]
pub fn hit_test_dock_visual(
    state: &VelorAppState,
    frame: &LayoutFrame,
    x_dip: f32,
    y_dip: f32,
) -> Option<usize> {
    let pos = state.config.position;
    let horizontal = matches!(pos, DockPosition::Bottom | DockPosition::Top);
    let island = main_dock_island(frame, state.config.layout);
    let base = frame.effective_icon_size;
    let mut best: Option<(usize, f32)> = None;
    for (idx, item) in frame.items.iter().enumerate() {
        let sc = state
            .icon_scales
            .get(idx)
            .map_or(item.scale, |s| s.value)
            .max(0.5);
        let default_axis = if horizontal {
            item.rect.x + item.rect.width * 0.5
        } else {
            item.rect.y + item.rect.height * 0.5
        };
        let axis = state
            .icon_x_offsets
            .get(idx)
            .map_or(default_axis, |s| s.value);
        let half = (base * sc + state.config.icon_spacing_dip * 0.5) * 0.5;
        let dist = if horizontal {
            (x_dip - axis).abs()
        } else {
            (y_dip - axis).abs()
        };
        let in_perp = match pos {
            DockPosition::Bottom => {
                y_dip >= island.y - base * (sc - 1.0).max(0.0) * 1.4 - 18.0
                    && y_dip <= frame.surface_bounds.y + frame.surface_bounds.height
            }
            DockPosition::Top => {
                y_dip >= frame.surface_bounds.y
                    && y_dip <= island.y + island.height + base * (sc - 1.0).max(0.0) * 1.4 + 18.0
            }
            DockPosition::Left => {
                x_dip >= frame.surface_bounds.x
                    && x_dip <= island.x + island.width + base * (sc - 1.0).max(0.0) * 1.4 + 18.0
            }
            DockPosition::Right => {
                x_dip >= island.x - base * (sc - 1.0).max(0.0) * 1.4 - 18.0
                    && x_dip <= frame.surface_bounds.x + frame.surface_bounds.width
            }
        };
        if in_perp && dist <= half && best.is_none_or(|(_, bd)| dist < bd) {
            best = Some((idx, dist));
        }
    }
    best.map(|(i, _)| i)
        .or_else(|| hit_test_items(&frame.items, Point::new(x_dip, y_dip)))
}

pub fn handle_left_down(state: &mut VelorAppState, frame: &LayoutFrame, x_dip: f32, y_dip: f32) {
    state.pressed_index = hit_test_dock_visual(state, frame, x_dip, y_dip);
    state.drag_origin_dip = state.pressed_index.map(|_| (x_dip, y_dip));
    state.drag_poof_alpha = 1.0;
}

pub fn handle_drag_move(
    state: &mut VelorAppState,
    host: &HostWindow,
    frame: &LayoutFrame,
    lx: f32,
    ly: f32,
) -> bool {
    let Some(pressed) = state.pressed_index else {
        return false;
    };
    if state.dragging_index.is_none()
        && let Some((ox, oy)) = state.drag_origin_dip
        && ((lx - ox).powi(2) + (ly - oy).powi(2)).sqrt() > 8.0
    {
        if state
            .apps
            .get(pressed)
            .is_some_and(|a| matches!(a.id.as_str(), "velor:recycle_bin" | "velor:stack_downloads"))
        {
            return false;
        }
        state.dragging_index = Some(pressed);
        host.set_mouse_capture(true);
    }
    let Some(idx) = state.dragging_index else {
        return false;
    };
    state.drag_cursor_dip = Some((lx, ly));

    let island = main_dock_island(frame, state.config.layout);
    let horizontal = matches!(
        state.config.position,
        DockPosition::Bottom | DockPosition::Top
    );
    let perp_dist = if horizontal {
        ((island.y + island.height * 0.5) - ly).abs()
    } else {
        ((island.x + island.width * 0.5) - lx).abs()
    };
    let is_pinned = state.apps.get(idx).is_some_and(|a| a.pinned);
    state.drag_poof_alpha = if is_pinned && perp_dist > 90.0 {
        0.42
    } else {
        1.0
    };

    let cursor_axis = if horizontal { lx } else { ly };
    let mut swapped = false;
    if idx > 0
        && let Some(prev) = frame.items.get(idx - 1)
    {
        let prev_c = if horizontal {
            prev.rect.x + prev.rect.width * 0.5
        } else {
            prev.rect.y + prev.rect.height * 0.5
        };
        if cursor_axis < prev_c + 4.0 {
            state.swap_apps_live(idx, idx - 1);
            state.dragging_index = Some(idx - 1);
            state.pressed_index = Some(idx - 1);
            swapped = true;
        }
    }
    if !swapped
        && idx + 1 < frame.items.len()
        && !state
            .apps
            .get(idx + 1)
            .is_some_and(|a| matches!(a.id.as_str(), "velor:recycle_bin" | "velor:stack_downloads"))
        && let Some(next) = frame.items.get(idx + 1)
    {
        let next_c = if horizontal {
            next.rect.x + next.rect.width * 0.5
        } else {
            next.rect.y + next.rect.height * 0.5
        };
        if cursor_axis > next_c - 4.0 {
            state.swap_apps_live(idx, idx + 1);
            state.dragging_index = Some(idx + 1);
            state.pressed_index = Some(idx + 1);
        }
    }
    true
}

#[allow(clippy::too_many_lines)]
pub fn handle_left_click(
    state: &mut VelorAppState,
    host: &HostWindow,
    frame: &LayoutFrame,
    x_dip: f32,
    y_dip: f32,
) {
    host.set_mouse_capture(false);
    state.pressed_index = None;
    state.drag_origin_dip = None;
    state.drag_cursor_dip = None;

    if let Some(drag_idx) = state.dragging_index.take() {
        let poof = state.drag_poof_alpha;
        state.drag_poof_alpha = 1.0;
        if poof < 0.6
            && let Some(app) = state.apps.get(drag_idx).cloned()
            && app.pinned
        {
            state.toggle_pin(&app.exe_path);
        } else {
            state.trigger_launch_bounce(drag_idx);
            state.config_dirty = true;
        }
        return;
    }

    if let Some(idx) = hit_test_dock_visual(state, frame, x_dip, y_dip)
        && let Some(app) = state.apps.get(idx).cloned()
    {
        let island = main_dock_island(frame, state.config.layout);
        let horiz = matches!(
            state.config.position,
            DockPosition::Bottom | DockPosition::Top
        );
        let (rcx, rcy) = if let Some(item) = frame.items.get(idx) {
            let base = frame.effective_icon_size;
            let sc = state.icon_scales.get(idx).map_or(item.scale, |s| s.value);
            let sz = base * sc;
            let lift = (sc - 1.0).max(0.0) * base * 0.35 + (sz - base) * 0.5;
            let axis = state.icon_x_offsets.get(idx).map_or(
                if horiz {
                    item.rect.x + item.rect.width * 0.5
                } else {
                    item.rect.y + item.rect.height * 0.5
                },
                |s| s.value,
            );
            match state.config.position {
                DockPosition::Bottom => (axis, island.y + 10.0 + base * 0.5 - lift),
                DockPosition::Top => (axis, island.y + 10.0 + base * 0.5 + lift),
                DockPosition::Left => (island.x + 10.0 + base * 0.5 + lift, axis),
                DockPosition::Right => (island.x + 10.0 + base * 0.5 - lift, axis),
            }
        } else {
            (x_dip, y_dip)
        };
        let ripple_color = if state.config.glow_color_mode == config::schema::GlowColorMode::Custom
        {
            state.config.glow_custom_color
        } else {
            let ac = config::ThemeConfig::builtin(&state.config.active_theme)
                .unwrap_or_default()
                .accent_color;
            [ac[0], ac[1], ac[2]]
        };
        crate::dock_fx::spawn_click_ripple(state, rcx, rcy, ripple_color);
        if app.id == "velor:recycle_bin" {
            win_platform::recycle_bin::open_recycle_bin();
            state.trigger_launch_bounce(idx);
            return;
        }
        if app.id == "velor:stack_downloads" {
            let anchor_x = state.hovered_anchor_screen.map_or(-1, |(sx, _)| sx);
            state.toggle_stack_requested = Some(anchor_x);
            state.trigger_launch_bounce(idx);
            return;
        }
        if let Some(hwnd) = app.primary_hwnd {
            state
                .flight
                .record("action", format!("activate {}", app.title));
            win_platform::window_tracker::activate_or_toggle_app(hwnd, &app.exe_path);
            if let Some(b) = state.icon_bounce_y.get_mut(idx) {
                b.velocity = 115.0;
            }
        } else if win_platform::window_tracker::launch_app(&app.exe_path) {
            state
                .flight
                .record("action", format!("launch {}", app.title));
            state.trigger_launch_bounce(idx);
        }
    }
}

pub fn handle_middle_click(state: &mut VelorAppState, frame: &LayoutFrame, x_dip: f32, y_dip: f32) {
    if let Some(idx) = hit_test_dock_visual(state, frame, x_dip, y_dip)
        && let Some(app) = state.apps.get(idx).cloned()
        && win_platform::window_tracker::launch_app(&app.exe_path)
    {
        state
            .flight
            .record("action", format!("new instance {}", app.title));
        state.trigger_launch_bounce(idx);
    }
}

pub fn compute_drop_slot(state: &VelorAppState, frame: &LayoutFrame, lx: f32, ly: f32) -> usize {
    let horizontal = matches!(
        state.config.position,
        DockPosition::Bottom | DockPosition::Top
    );
    let cursor_axis = if horizontal { lx } else { ly };
    let limit = state.pinned_count.min(frame.items.len());
    let mut slot = 0;
    for item in frame.items.iter().take(limit) {
        let c = if horizontal {
            item.rect.x + item.rect.width * 0.5
        } else {
            item.rect.y + item.rect.height * 0.5
        };
        if cursor_axis > c {
            slot += 1;
        }
    }
    slot
}

pub fn handle_files_dropped(state: &mut VelorAppState, raw_paths: &[String], slot: usize) -> bool {
    let mut insert_idx = slot.min(state.config.pinned_apps.len());
    let mut changed = false;
    let mut focus_key: Option<String> = None;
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
        focus_key = Some(key.clone());
        if let Some(existing_idx) = state
            .config
            .pinned_apps
            .iter()
            .position(|existing| existing.to_lowercase() == key)
        {
            let moved = state.config.pinned_apps.remove(existing_idx);
            let adj = if existing_idx < insert_idx {
                insert_idx.saturating_sub(1)
            } else {
                insert_idx
            }
            .min(state.config.pinned_apps.len());
            state.config.pinned_apps.insert(adj, moved);
            insert_idx = adj + 1;
            changed = true;
        } else {
            state.config.pinned_apps.insert(insert_idx, target);
            insert_idx += 1;
            changed = true;
        }
    }
    if changed {
        state.config_dirty = true;
        state.refresh_apps();
        if let Some(key) = focus_key
            && let Some(new_idx) = state.apps.iter().position(|a| a.id == key)
        {
            state.trigger_launch_bounce(new_idx);
        }
    }
    changed
}
