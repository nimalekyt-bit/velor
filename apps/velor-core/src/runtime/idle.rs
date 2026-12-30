use super::{UiSurfaces, VelorAppState};
use std::time::{Duration, Instant};
pub(super) fn stop_if_revoked(smoke: bool, g: &mut VelorAppState, ui: &mut UiSurfaces) -> bool {
    if smoke || !win_platform::watchdog::revoked() {
        return false;
    }
    ui.work_area.disarm();
    g.replacement_ready = false;
    true
}

pub(super) struct LoopClock {
    pub start: Instant,
    last_tick: Instant,
    pub last_win_poll: Instant,
    pub last_idle_glow: Instant,
    pub last_capture_change: Instant,
    pub last_frame_at: Instant,
    pub capture_watch: win_platform::capture_watch::CaptureToolWatch,
    pub battery: bool,
    power_checked: Instant,
    power_watch: Option<win_platform::power_monitor::state_watch::Watch>,
    power_revision: u64,
    edge: Option<win_platform::edge_watch::Watch>,
    pub pending_reload: Option<Instant>,
    pub iterations: u64,
}
impl LoopClock {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            start: now,
            last_tick: now,
            last_win_poll: now,
            last_idle_glow: now,
            last_capture_change: now,
            last_frame_at: now,
            capture_watch: win_platform::capture_watch::CaptureToolWatch::default(),
            battery: super::query_power_state().on_battery,
            power_checked: now,
            power_watch: win_platform::power_monitor::state_watch::Watch::subscribe(),
            power_revision: win_platform::power_monitor::state_watch::revision(),
            edge: None,
            pending_reload: None,
            iterations: 0,
        }
    }
    pub fn advance(&mut self, now: Instant) -> f32 {
        let elapsed = now.duration_since(self.last_tick);
        self.last_tick = now;
        let revision = win_platform::power_monitor::state_watch::revision();
        if revision != self.power_revision
            || now.duration_since(self.power_checked).as_secs()
                >= if self.power_watch.as_ref().is_some_and(|w| w.complete()) {
                    300
                } else {
                    60
                }
        {
            self.power_revision = revision;
            self.battery = super::query_power_state().on_battery;
            self.power_checked = now;
        }
        elapsed.as_secs_f32().clamp(0.001, 0.05)
    }
    fn sync_edges(&mut self, g: &VelorAppState) {
        let enabled = g.config.smart_autohide
            && !g.game_guard_paused
            && !g.session_locked
            && !g.hidden_by_user;
        let rects = if enabled {
            g.monitors
                .iter()
                .map(|m| {
                    let mut r = m.bounds;
                    let pad = (14. * m.scale_factor().factor()).round() as i32;
                    match g.config.position {
                        core_types::DockPosition::Bottom => r.top = r.bottom - pad,
                        core_types::DockPosition::Top => r.bottom = r.top + pad,
                        core_types::DockPosition::Left => r.right = r.left + pad,
                        core_types::DockPosition::Right => r.left = r.right - pad,
                    };
                    r
                })
                .collect()
        } else {
            vec![]
        };
        win_platform::edge_watch::Watch::sync(&mut self.edge, rects);
    }
    pub fn wait(&self, now: Instant, delay: Duration, limit: Option<u64>) {
        let delay = limit.map_or(delay, |s| {
            delay.min(
                Duration::from_secs(s).saturating_sub(now.saturating_duration_since(self.start)),
            )
        });
        let remaining = delay.saturating_sub(now.elapsed());
        if !remaining.is_zero() {
            win_platform::wake::wait(remaining);
        }
    }
}

// Animation clocks are independent. An active popup must not force a dock present.
impl LoopClock {
    pub(super) fn schedule(
        &mut self,
        now: Instant,
        mut delay: Duration,
        g: &VelorAppState,
        ui: &UiSurfaces,
        switching: bool,
    ) -> Duration {
        if delay.is_zero() {
            return delay;
        }
        if g.shutdown_requested {
            return Duration::ZERO;
        }
        if win_platform::window_activate::restore_pending()
            || switching
            || g.external_drag_active
            || g.dragging_index.is_some()
            || ui.top_bar.as_ref().is_some_and(|bar| bar.hovering)
            || ui.multi_mon.animating()
        {
            delay = delay.min(Duration::from_millis(8));
        } else if let Some(audio_dt) = audio_interval(g, ui) {
            delay = delay.min(audio_dt);
        }
        self.sync_edges(g);
        // F11 may change the frame in place without changing the foreground
        // window. Bound detection latency even while the primary dock is hidden.
        if g.monitor_guard.any_paused() {
            delay = delay.min(Duration::from_millis(180));
        }
        if ui.watchdog.is_some() && !g.replacement_ready {
            delay = delay.min(Duration::from_millis(50));
        }
        if ui.top_bar.is_some() {
            delay = delay.min(if g.config.perf_hud_enabled {
                Duration::from_millis(500)
            } else {
                minute_delay()
            });
        }
        // Keep the existing input freshness and restoration leases intact.
        if g.replacement_ready || g.config.velor_alt_tab || g.config.clipboard_history {
            delay = delay.min(Duration::from_secs(2));
        }
        if ui.watchdog.is_some() {
            delay = delay.min(crate::autostart::WATCHDOG_PULSE_INTERVAL);
        }
        if g.config_dirty && g.next_config_retry.is_none() || g.display_changed {
            return Duration::ZERO;
        }
        earliest(
            now,
            delay,
            [
                self.pending_reload
                    .filter(|_| !g.config_dirty)
                    .map(|t| t + Duration::from_millis(80)),
                g.next_config_retry.filter(|_| g.config_dirty),
                ui.work_schedule.deadline().filter(|t| *t > now),
                g.monitor_guard.deadline(),
                g.activity.deadline(),
                ui.auto_profiles.deadline(),
                ui.watchdog
                    .as_ref()
                    .map(crate::autostart::Watchdog::next_pulse),
                g.autohide_deadline,
                Some(self.last_win_poll + Duration::from_secs(30)),
                Some(
                    self.power_checked
                        + Duration::from_secs(
                            if self.power_watch.as_ref().is_some_and(|w| w.complete()) {
                                300
                            } else {
                                60
                            },
                        ),
                ),
                ui.snap.deadline(),
                ui.top_bar.as_ref().and_then(|bar| bar.island_deadline()),
                ui.multi_mon.next_island_event(),
                ui.volume_osd
                    .next_poll()
                    .filter(|_| !g.game_guard_paused && !g.session_locked),
            ],
        )
    }
}
fn audio_interval(g: &VelorAppState, ui: &UiSurfaces) -> Option<Duration> {
    if g.audio_peak <= 0.015 || g.session_locked || g.game_guard_paused {
        return None;
    }
    let dock_audio = (!g.hidden_by_user && !g.auto_hidden)
        && (g.config.audio_reactive_dock || g.config.audio_light);
    let bar_audio = ui.top_bar.is_some() && g.config.audio_header;
    let wp_audio = g.config.live_wallpaper_audio
        && g.config.live_wallpaper_mode != config::schema::LiveWallpaperMode::Off;
    if !dock_audio && !bar_audio && !wp_audio {
        return None;
    }
    let hz = g
        .monitors
        .iter()
        .find(|m| m.is_primary)
        .map_or(60, |m| m.refresh_hz)
        .clamp(60, 120);
    Some(Duration::from_micros(1_000_000 / u64::from(hz)))
}

impl LoopClock {
    pub(super) fn sync_capture(
        &mut self,
        args: &crate::cli::CliArgs,
        now: Instant,
        host: &win_platform::window_host::HostWindow,
        theme: &config::ThemeConfig,
        guard: &mut VelorAppState,
        rctx: &mut crate::frame_render::RenderContext,
    ) {
        if args.smoke_test || args.live_backdrop {
            return;
        }
        let changed = self.capture_watch.poll(now);
        let friendly = guard.config.screenshot_friendly || self.capture_watch.is_active();
        let next = crate::event_dispatch::should_use_capture(
            theme.material,
            args.live_backdrop,
            friendly,
            rctx.capture_allowed,
        );
        if next != rctx.use_capture {
            rctx.use_capture = next;
            host.set_exclude_from_capture(next);
            guard.backdrop_refresh_requested = true;
            if let Some(ref mut cap) = rctx.capture {
                cap.invalidate();
            }
            rctx.scheduler.request_redraw();
            tracing::info!(
                capture_tool_active = self.capture_watch.is_active(),
                live_capture = next,
                changed,
                "auto-adjusted capture affinity"
            );
        }
    }
}

pub(crate) fn minute_delay() -> Duration {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    minute_delay_at(elapsed)
}
fn minute_delay_at(elapsed: Duration) -> Duration {
    Duration::from_secs(60) - Duration::from_nanos((elapsed.as_nanos() % 60_000_000_000) as u64)
}
fn earliest<const N: usize>(
    now: Instant,
    delay: Duration,
    deadlines: [Option<Instant>; N],
) -> Duration {
    deadlines
        .into_iter()
        .flatten()
        .fold(delay, |d, t| d.min(t.saturating_duration_since(now)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_clock_sleeps_until_the_next_wall_minute_without_900ms_polls() {
        assert_eq!(
            minute_delay_at(Duration::from_secs(120)),
            Duration::from_secs(60)
        );
        assert_eq!(
            minute_delay_at(Duration::from_secs(123)),
            Duration::from_secs(57)
        );
        assert_eq!(
            minute_delay_at(Duration::from_millis(179900)),
            Duration::from_millis(100)
        );
        let now = Instant::now();
        assert_eq!(
            earliest(now, Duration::from_secs(60), [None; 8]),
            Duration::from_secs(60)
        );
        assert_eq!(
            earliest(
                now,
                Duration::from_secs(60),
                [Some(now + Duration::from_secs(30))]
            ),
            Duration::from_secs(30)
        );
    }
    #[test]
    fn idle_preserves_maintenance_but_never_delays_animation_or_reload() {
        let now = Instant::now();
        let idle = Duration::from_secs(2);
        let frame = Duration::from_millis(8);
        let debounce = Duration::from_millis(80);
        assert_eq!(earliest(now, idle, [None; 3]), idle);
        let timers = [Some(now + debounce), None, Some(now + idle)];
        assert_eq!(earliest(now, idle, timers), debounce);
        assert_eq!(earliest(now, frame, timers), frame);
        assert_eq!(earliest(now + idle, frame, timers), Duration::ZERO);
    }
}
