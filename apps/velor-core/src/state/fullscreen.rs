use super::VelorAppState;
use core_types::MonitorId;
use game_guard::{FullscreenSignal, ProcessRules};
use std::time::Instant;

fn record(id: MonitorId, primary: bool, paused: bool, s: &FullscreenSignal) {
    let flags = &s.flags;
    tracing::info!(
        monitor=id.0, primary, game_guard_paused=paused, reason=s.reason, class=?flags.class,
        style=format_args!("{:#010x}",flags.style), ex_style=format_args!("{:#010x}",flags.ex_style),
        cloaked=flags.cloaked, owned=flags.owned, layer=?flags.layer, exclusive=s.exclusive,
        "Game Guard monitor transition"
    );
}

impl VelorAppState {
    pub fn update_fullscreen(
        &mut self,
        smoke_test: bool,
        rules: &ProcessRules,
        now: Instant,
    ) -> bool {
        let enabled = self.config.game_guard.enabled && !smoke_test && !self.session_locked;
        let mut changed = false;
        let primary = self
            .monitors
            .iter()
            .find(|m| m.is_primary)
            .or_else(|| self.monitors.first())
            .map(|m| m.id);
        let mut logged_primary = false;
        if enabled {
            let signal = game_guard::detect_fullscreen_signal(rules);
            self.monitor_guard.update(
                &self.monitors,
                rules,
                now,
                self.display_changed,
                &signal,
                |id, paused, s| {
                    let is_primary = Some(id) == primary;
                    record(id, is_primary, paused, s);
                    logged_primary |= is_primary;
                    changed = true;
                },
            );
            self.fullscreen_monitor = signal
                .monitor
                .filter(|id| self.monitor_guard.is_paused(*id));
            self.switch_game_excluded = signal.exclusive && self.fullscreen_monitor.is_some();
        } else {
            changed = self.monitor_guard.any_paused();
            self.monitor_guard.clear();
            self.fullscreen_monitor = None;
            self.switch_game_excluded = false;
        }
        let primary_paused = primary.is_some_and(|id| self.fullscreen_on(id));
        if self.game_guard_paused != primary_paused {
            self.game_guard_paused = primary_paused;
            if !logged_primary {
                let reason = if self.session_locked {
                    "session-locked"
                } else if enabled {
                    "primary-changed"
                } else {
                    "disabled"
                };
                tracing::info!(
                    game_guard_paused = primary_paused,
                    reason,
                    "primary dock visibility"
                );
            }
            changed = true;
        }
        changed
    }

    pub fn fullscreen_on(&self, monitor: MonitorId) -> bool {
        self.monitor_guard.is_paused(monitor)
    }
}
