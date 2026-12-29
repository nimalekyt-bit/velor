use super::{UiSurfaces, VelorAppState};
use std::time::{Duration, Instant};

pub(super) struct LoopClock {
    pub start: Instant,
    last_tick: Instant,
    pub last_win_poll: Instant,
    pub last_idle_glow: Instant,
    pub battery: bool,
    power_checked: Instant,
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
            battery: super::query_power_state().on_battery,
            power_checked: now,
            pending_reload: None,
            iterations: 0,
        }
    }
    pub fn advance(&mut self, now: Instant) -> f32 {
        let elapsed = now.duration_since(self.last_tick);
        self.last_tick = now;
        if now.duration_since(self.power_checked).as_secs() >= 2 {
            self.battery = super::query_power_state().on_battery;
            self.power_checked = now;
        }
        elapsed.as_secs_f32().clamp(0.001, 0.05)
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
        &self,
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
            || (g.audio_peak > 0.015 && !g.session_locked && !g.game_guard_paused)
        {
            delay = delay.min(Duration::from_millis(8));
        }
        if g.config.smart_autohide && !g.game_guard_paused && !g.session_locked && !g.hidden_by_user
        {
            delay = delay.min(Duration::from_millis(if g.auto_hidden { 16 } else { 100 }));
        }
        // F11 may change the frame in place without changing the foreground
        // window. Bound detection latency even while the primary dock is hidden.
        if g.monitor_guard.any_paused() {
            delay = delay.min(Duration::from_millis(180));
        }
        if ui.watchdog.is_some() && !g.replacement_ready {
            delay = delay.min(Duration::from_millis(50));
        }
        if ui.top_bar.is_some() {
            delay = delay.min(Duration::from_millis(if g.config.perf_hud_enabled {
                500
            } else {
                900
            }));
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
