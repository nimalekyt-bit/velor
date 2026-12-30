use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Preset {
    Five,
    Fifteen,
    Focus,
    Break,
}

impl Preset {
    fn span(self) -> Duration {
        let mins = match self {
            Self::Five | Self::Break => 5,
            Self::Fifteen => 15,
            Self::Focus => 25,
        };
        Duration::from_secs(mins * 60)
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Focus => "island-focus",
            Self::Break => "island-break",
            _ => "island-timer",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TimerEvent {
    None,
    BreakStarted,
    Finished,
}

#[derive(Default, Debug)]
pub(super) struct Timer {
    pub(super) mode: Option<Preset>,
    pub(super) custom_seconds: u64,
    pub(super) total_seconds: u64,
    pub(super) seconds: u64,
    end: Option<Instant>,
    paused: Duration,
}

const DEFAULT_CUSTOM_SECS: u64 = 25 * 60;
const MIN_TIMER_SECS: u64 = 10;
const MAX_TIMER_SECS: u64 = 9 * 3600 + 59 * 60 + 59;

impl Timer {
    pub(super) fn active(&self) -> bool {
        self.mode.is_some() || self.seconds > 0
    }
    pub(super) fn running(&self) -> bool {
        self.end.is_some()
    }
    pub(super) fn preset_seconds(&self) -> u64 {
        if self.custom_seconds > 0 {
            self.custom_seconds
        } else {
            DEFAULT_CUSTOM_SECS
        }
    }
    pub(super) fn start(&mut self, mode: Preset, now: Instant) {
        let secs = mode.span().as_secs();
        self.mode = Some(mode);
        self.custom_seconds = secs;
        self.total_seconds = secs;
        self.end = Some(now + mode.span());
        self.seconds = secs;
        self.paused = Duration::ZERO;
    }
    pub(super) fn start_custom(&mut self, now: Instant) {
        let secs = self.preset_seconds().clamp(MIN_TIMER_SECS, MAX_TIMER_SECS);
        self.mode = None;
        self.custom_seconds = secs;
        self.total_seconds = secs;
        self.seconds = secs;
        self.end = Some(now + Duration::from_secs(secs));
        self.paused = Duration::ZERO;
    }
    pub(super) fn adjust_seconds(&mut self, delta: i64, now: Instant) {
        self.update(now);
        let apply = |base: u64| -> u64 {
            let next = i128::from(base) + i128::from(delta);
            next.clamp(i128::from(MIN_TIMER_SECS), i128::from(MAX_TIMER_SECS)) as u64
        };
        if let Some(end) = self.end {
            let left = end.saturating_duration_since(now);
            let cur = left.as_secs() + u64::from(left.subsec_nanos() != 0);
            let next = apply(cur);
            self.end = Some(now + Duration::from_secs(next));
            self.seconds = next;
            self.total_seconds = self.total_seconds.max(next);
            self.custom_seconds = next;
        } else if !self.paused.is_zero() {
            let cur = self.paused.as_secs() + u64::from(self.paused.subsec_nanos() != 0);
            let next = apply(cur);
            self.paused = Duration::from_secs(next);
            self.seconds = next;
            self.total_seconds = self.total_seconds.max(next);
            self.custom_seconds = next;
        } else {
            let next = apply(self.preset_seconds());
            self.custom_seconds = next;
            self.total_seconds = next;
            if self.active() {
                self.seconds = next;
            }
        }
    }
    pub(super) fn toggle(&mut self, now: Instant) {
        self.update(now);
        if let Some(end) = self.end.take() {
            self.paused = end.saturating_duration_since(now);
        } else if !self.paused.is_zero() {
            self.end = Some(now + self.paused);
            self.paused = Duration::ZERO;
        } else if let Some(mode) = self.mode {
            self.start(
                if mode == Preset::Break {
                    Preset::Focus
                } else {
                    mode
                },
                now,
            );
        } else {
            self.start_custom(now);
        }
    }
    pub(super) fn update(&mut self, now: Instant) -> (bool, TimerEvent) {
        let Some(mut end) = self.end else {
            return (false, TimerEvent::None);
        };
        let mut changed = false;
        let mut event = TimerEvent::None;
        if now >= end && self.mode == Some(Preset::Focus) {
            self.mode = Some(Preset::Break);
            let span = Preset::Break.span();
            self.total_seconds = span.as_secs();
            end += span;
            self.end = Some(end);
            changed = true;
            event = TimerEvent::BreakStarted;
        }
        let left = end.saturating_duration_since(now);
        if left.is_zero() {
            self.end = None;
            event = TimerEvent::Finished;
        }
        let old = self.seconds;
        self.seconds = left.as_secs() + u64::from(left.subsec_nanos() != 0);
        (
            old != self.seconds || changed || event != TimerEvent::None,
            event,
        )
    }
    pub(super) fn deadline(&self, now: Instant) -> Option<Instant> {
        self.end.map(|end| {
            end.checked_sub(Duration::from_secs(self.seconds.saturating_sub(1)))
                .unwrap_or(now)
                .max(now)
        })
    }
    pub(super) fn fraction(&self) -> f32 {
        let total = if self.total_seconds > 0 {
            self.total_seconds
        } else if let Some(mode) = self.mode {
            mode.span().as_secs()
        } else {
            self.preset_seconds()
        };
        if total == 0 {
            0.
        } else {
            (self.seconds as f32 / total as f32).clamp(0., 1.)
        }
    }
}
