use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Preset {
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

#[derive(Default, Debug)]
pub(super) struct Timer {
    pub(super) mode: Option<Preset>,
    pub(super) seconds: u64,
    end: Option<Instant>,
    paused: Duration,
}

impl Timer {
    pub(super) fn active(&self) -> bool {
        self.mode.is_some()
    }
    pub(super) fn running(&self) -> bool {
        self.end.is_some()
    }
    pub(super) fn start(&mut self, mode: Preset, now: Instant) {
        self.mode = Some(mode);
        self.end = Some(now + mode.span());
        self.seconds = mode.span().as_secs();
        self.paused = Duration::ZERO;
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
        }
    }
    pub(super) fn update(&mut self, now: Instant) -> bool {
        let Some(mut end) = self.end else {
            return false;
        };
        let mut changed = false;
        if now >= end && self.mode == Some(Preset::Focus) {
            self.mode = Some(Preset::Break);
            end += Preset::Break.span();
            self.end = Some(end);
            changed = true;
        }
        let left = end.saturating_duration_since(now);
        if left.is_zero() {
            self.end = None;
        }
        let old = self.seconds;
        self.seconds = left.as_secs() + u64::from(left.subsec_nanos() != 0);
        old != self.seconds || changed
    }
    pub(super) fn deadline(&self, now: Instant) -> Option<Instant> {
        self.end.map(|end| {
            end.checked_sub(Duration::from_secs(self.seconds.saturating_sub(1)))
                .unwrap_or(now)
                .max(now)
        })
    }
    pub(super) fn fraction(&self) -> f32 {
        self.mode
            .map_or(0., |mode| self.seconds as f32 / mode.span().as_secs_f32())
    }
}
