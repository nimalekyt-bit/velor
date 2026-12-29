use crate::detector::{FullscreenSignal, detect_fullscreen_signal, inspect};
use crate::rules::ProcessRules;
use core_types::{MonitorId, MonitorInfo};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use win_platform::window_tracker::presentation::WindowProbe;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint};

const ENTER: Duration = Duration::from_millis(120);
const EXIT: Duration = Duration::from_millis(180);
const CHECK: Duration = Duration::from_millis(180);

#[derive(Debug, Default)]
struct Track {
    paused: bool,
    pending: Option<(isize, Instant)>,
}

impl Track {
    fn observe(&mut self, s: &FullscreenSignal, now: Instant) -> bool {
        if self.paused == s.active {
            self.pending = None;
            return false;
        }
        // Two different short-lived popups must never add up to one dwell.
        // While leaving, changes of focus must not extend the grace period.
        let source = if s.active { s.source } else { 0 };
        if !(s.active && s.immediate) {
            let (id, deadline) = self
                .pending
                .get_or_insert((source, now + if s.active { ENTER } else { EXIT }));
            if *id != source {
                *id = source;
                *deadline = now + ENTER;
            }
            if now < *deadline {
                return false;
            }
        }
        self.paused = s.active;
        self.pending = None;
        true
    }
}

#[derive(Debug, Default)]
pub struct GameGuardMonitorState {
    tracks: HashMap<MonitorId, Track>,
    checked: Option<Instant>,
    foreground: Option<(isize, Option<MonitorId>, bool)>,
}

impl GameGuardMonitorState {
    pub fn poll(
        &mut self,
        monitors: &[MonitorInfo],
        rules: &ProcessRules,
        now: Instant,
        force: bool,
    ) {
        let signal = detect_fullscreen_signal(rules);
        self.update(monitors, rules, now, force, &signal, |_, _, _| {});
    }

    /// Merge the foreground and center probes before applying hysteresis. Only
    /// one sample per output is allowed, including on a single-monitor desktop.
    pub fn update(
        &mut self,
        monitors: &[MonitorInfo],
        rules: &ProcessRules,
        now: Instant,
        force: bool,
        fg: &FullscreenSignal,
        mut changed: impl FnMut(MonitorId, bool, &FullscreenSignal),
    ) {
        let key = (fg.source, fg.display, fg.active);
        let scan = force
            || self.foreground != Some(key)
            || self
                .checked
                .is_none_or(|last| now.saturating_duration_since(last) >= CHECK)
            || self.deadline().is_some_and(|deadline| now >= deadline);
        self.foreground = Some(key);
        if scan {
            self.checked = Some(now);
            self.tracks
                .retain(|id, _| monitors.iter().any(|m| m.id == *id));
        }
        for mon in monitors {
            let background;
            let signal =
                if fg.display == Some(mon.id) || monitors.len() == 1 && fg.display.is_none() {
                    fg
                } else if scan {
                    background = covered(mon, rules);
                    &background
                } else {
                    continue;
                };
            let track = self.tracks.entry(mon.id).or_default();
            if track.observe(signal, now) {
                changed(mon.id, track.paused, signal);
            }
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.tracks
            .values()
            .filter_map(|t| t.pending.map(|(_, at)| at))
            .min()
    }

    pub fn set_paused(&mut self, monitor: MonitorId, paused: bool) {
        self.tracks.insert(
            monitor,
            Track {
                paused,
                pending: None,
            },
        );
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.checked = None;
        self.foreground = None;
    }

    #[must_use]
    pub fn is_paused(&self, monitor: MonitorId) -> bool {
        self.tracks.get(&monitor).is_some_and(|track| track.paused)
    }

    #[must_use]
    pub fn any_paused(&self) -> bool {
        self.tracks.values().any(|track| track.paused)
    }
}

fn covered(monitor: &MonitorInfo, rules: &ProcessRules) -> FullscreenSignal {
    let rect = monitor.bounds;
    let center = POINT {
        x: rect.left + rect.width() / 2,
        y: rect.top + rect.height() / 2,
    };
    // SAFETY: the visible center can be a child of the actual browser window.
    let hwnd = unsafe { GetAncestor(WindowFromPoint(center), GA_ROOT) };
    if let Some(probe) = WindowProbe::read(hwnd)
        && probe.monitor == monitor.id
    {
        return inspect(probe, rules, false, false);
    }
    FullscreenSignal::inactive("center-uncovered")
}

#[cfg(test)]
mod tests;
