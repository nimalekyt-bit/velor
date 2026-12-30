use super::*;
#[allow(clippy::too_many_arguments)]
pub(super) fn poll_runtime_signals(
    smoke_test: bool,
    rules: &ProcessRules,
    now: Instant,
    last_win_poll: &mut Instant,
    win_events: &WinEventWatcher,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    let sources = guard.config.island_sources && !guard.safe_mode && !guard.session_locked;
    guard.island_activity = guard
        .activity
        .snapshot(sources, now, guard.updater.progress());
    if guard.display_changed {
        let monitors = win_platform::display_topology::enumerate_monitors();
        if !monitors.is_empty() {
            let changed = !crate::multi_monitor::same_work_geometry(&monitors, &guard.monitors);
            surfaces.work_schedule.observe(now, changed);
            guard.monitors = monitors;
        }
        rctx.hdr_info = render_engine::hdr_tonemap::query_primary_hdr_info(&rctx.gpu.device);
        guard.backdrop_refresh_requested = true;
    }
    let was_paused = guard.game_guard_paused;
    let guard_changed = guard.update_fullscreen(smoke_test, rules, now);
    guard.display_changed = false;
    if guard_changed {
        rctx.scheduler.request_redraw();
    }
    if !was_paused
        && guard.game_guard_paused
        && let Some(ref mut cap) = rctx.capture
    {
        cap.release_for_game_mode();
    }
    guard.tray_icon_count = surfaces.tray_bridge.active_count();
    let events_dirty = win_events.take_dirty();
    let fallback_due = now.duration_since(*last_win_poll).as_millis() >= 30_000;
    if (events_dirty || fallback_due) && guard.refresh_apps() {
        rctx.scheduler.request_redraw();
    }
    if events_dirty {
        guard_maximized_windows(smoke_test, now, guard, surfaces);
    }
    let layout_changed = !smoke_test
        && !guard.session_locked
        && !guard.game_guard_paused
        && surfaces.prev_work_sig.as_ref()
            != Some(&crate::autostart::WorkAreaSignature::new(guard));
    let awaiting_ready = surfaces.watchdog.is_some() && !guard.replacement_ready;
    let event = shell_event(
        win_events.take_taskbar_shown(),
        guard.replacement_ready,
        guard_changed,
        layout_changed,
    );
    // A transient Explorer reveal only requests a hide/lease check. Never
    // enqueue a geometry write for Alt+Tab, Game Guard, or a window event.
    let was_ready = guard.replacement_ready;
    let watchdog_due = surfaces
        .watchdog
        .as_ref()
        .is_some_and(|w| w.needs_pulse(now));
    if fallback_due || watchdog_due || awaiting_ready || event.check_watchdog {
        if fallback_due {
            *last_win_poll = now;
            win_platform::image_decode::compact_wallpaper_cache(now);
            if guard.poll_recycle_bin() {
                rctx.scheduler.request_redraw();
            }
            if surfaces.retry_work_area || work_area_lost(guard) {
                surfaces.work_schedule.retry();
            }
        }
        ensure_watchdog_spawned(smoke_test, guard, surfaces);
    }
    if was_paused && !guard.game_guard_paused && !guard.session_locked && work_area_lost(guard) {
        surfaces.work_schedule.retry();
    }
    if was_ready && !guard.replacement_ready && !win_platform::watchdog::revoked() {
        // The fallback just restored Windows. Re-apply the real layout once
        // protection is ready again, even if the user did not edit the config.
        surfaces.prev_work_sig = None;
    }
    if event.sync_layout
        || (!was_ready && guard.replacement_ready)
        || surfaces.work_schedule.reason(now, false, false).is_some()
    {
        sync_work_area(smoke_test, guard, surfaces);
    }
}

struct ShellEvent {
    check_watchdog: bool,
    sync_layout: bool,
}
fn guard_maximized_windows(
    smoke_test: bool,
    now: Instant,
    guard: &VelorAppState,
    surfaces: &mut UiSurfaces,
) {
    if smoke_test
        || guard.session_locked
        || guard.game_guard_paused
        || guard.config.layout != core_types::LayoutMode::DualBar
        || guard.hidden_by_user
        || (guard.config.taskbar_mode == core_types::TaskbarMode::ReplaceWindows
            && !guard.replacement_ready)
        || surfaces
            .last_work_guard
            .is_some_and(|t| now.duration_since(t).as_millis() < 1_200)
    {
        return;
    }
    surfaces.last_work_guard = Some(now);
    let monitors = win_platform::display_topology::enumerate_monitors();
    if monitors_lost_top(&monitors, guard) {
        surfaces.work_schedule.retry();
        return;
    }
    // Catch maximized framed apps (e.g. AyuGram / Telegram / Qt6) that slip
    // above rcWork.top even when Windows did not reset rcWork itself.
    for m in &monitors {
        let on_display = m.is_primary || guard.config.display.multi_monitor_bars;
        if on_display && !guard.fullscreen_on(m.id) && m.work_area.top > m.bounds.top {
            win_platform::window_tracker::clamp_windows_to_work_area(m.work_area, m.bounds);
        }
    }
}

fn work_area_lost(guard: &VelorAppState) -> bool {
    if guard.config.layout != core_types::LayoutMode::DualBar || guard.hidden_by_user {
        return false;
    }
    let monitors = win_platform::display_topology::enumerate_monitors();
    monitors_lost_top(&monitors, guard)
}
fn monitors_lost_top(monitors: &[core_types::MonitorInfo], guard: &VelorAppState) -> bool {
    monitors.iter().any(|m| {
        let on_display = m.is_primary || guard.config.display.multi_monitor_bars;
        on_display && !guard.fullscreen_on(m.id) && m.work_area.top <= m.bounds.top
    })
}
fn shell_event(
    taskbar_shown: bool,
    ready: bool,
    guard_changed: bool,
    layout_changed: bool,
) -> ShellEvent {
    ShellEvent {
        check_watchdog: (taskbar_shown && ready) || guard_changed || layout_changed,
        sync_layout: layout_changed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alt_tab_and_taskbar_reveal_check_protection_without_reapplying_geometry() {
        for guard_changed in [false, true] {
            for shown in [false, true] {
                let event = shell_event(shown, true, guard_changed, false);
                assert_eq!(event.check_watchdog, shown || guard_changed);
                assert!(!event.sync_layout);
            }
        }
        assert!(!shell_event(true, false, false, false).check_watchdog);
        assert!(shell_event(false, true, false, true).sync_layout);
    }
    #[test]
    fn watchdog_heartbeat_fires_independently_of_the_30s_fallback_poll() {
        use std::time::Duration;
        let start = Instant::now();
        let interval = crate::autostart::WATCHDOG_PULSE_INTERVAL;
        assert!(interval <= Duration::from_secs(5));
        assert!(interval * 3 <= Duration::from_millis(15_000));
        assert!(start + interval < start + Duration::from_secs(30));
    }
}
