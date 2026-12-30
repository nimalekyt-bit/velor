//! One non-blocking acquire per output per UI tick. Restrict only background
//! updates on battery, leaving UI animation, text and icon rendering untouched.
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
const AC_INTERVAL: Duration = Duration::from_millis(50);
const POWER_INTERVAL: Duration = Duration::from_millis(83);

thread_local! {
    static FRAME: Cell<(u64,bool)> = const { Cell::new((0,false)) };
}

/// Call exactly once on the rendering thread before processing a frame.
/// Callers without a loop (startup, standalone previews) still capture on demand.
pub fn begin_frame(power_saving: bool) {
    FRAME.set((FRAME.get().0.wrapping_add(1).max(1), power_saving));
}

#[derive(Default)]
pub(super) struct Cadence {
    last_tick: u64,
    last_update: Option<Instant>,
}

impl Cadence {
    pub(super) fn due(&mut self, valid: bool) -> bool {
        let (tick, saving) = FRAME.get();
        self.check(tick, saving, valid, Instant::now())
    }
    fn check(&mut self, tick: u64, saving: bool, valid: bool, now: Instant) -> bool {
        if tick != 0 && tick == self.last_tick {
            return false;
        }
        self.last_tick = tick;
        let interval = if saving { POWER_INTERVAL } else { AC_INTERVAL };
        if valid
            && self
                .last_update
                .is_some_and(|last| now.duration_since(last) < interval)
        {
            return false;
        }
        self.last_update = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_outputs_share_one_capture_each_per_tick() {
        let mut a = Cadence::default();
        let mut b = Cadence::default();
        let now = Instant::now();
        assert!(a.check(1, false, false, now));
        assert!(!a.check(1, false, false, now));
        assert!(b.check(1, false, true, now));
        assert!(a.check(2, false, true, now + AC_INTERVAL));
    }
    #[test]
    fn power_limit_excludes_first_frame_and_resumes_immediately_on_ac() {
        let mut c = Cadence::default();
        let now = Instant::now();
        assert!(c.check(1, true, false, now));
        assert!(c.check(2, true, false, now));
        assert!(!c.check(3, true, true, now + Duration::from_millis(10)));
        assert!(c.check(4, true, true, now + POWER_INTERVAL));
        assert!(!c.check(
            5,
            false,
            true,
            now + POWER_INTERVAL + Duration::from_millis(10)
        ));
        assert!(c.check(6, false, true, now + POWER_INTERVAL + AC_INTERVAL));
    }
}
