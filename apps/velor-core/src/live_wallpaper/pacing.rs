pub(super) fn target(refresh: u32, choice: Option<u32>, cap: Option<u32>) -> u32 {
    let limit = choice
        .filter(|v| [30, 60, 90, 120].contains(v))
        .unwrap_or(60);
    refresh.clamp(1, limit).min(cap.unwrap_or(limit).max(1))
}
#[test]
fn opt_in_respects_refresh_and_global_limit() {
    assert_eq!(target(144, None, None), 60);
    assert_eq!(target(144, Some(120), None), 120);
    assert_eq!(target(60, Some(120), None), 60);
    assert_eq!(target(144, Some(120), Some(50)), 50);
    assert_eq!(target(144, Some(500), None), 60);
}
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct FrameClock {
    pub next: Option<Instant>,
    hz: u32,
}

impl FrameClock {
    pub fn due(&mut self, now: Instant, hz: u32) -> bool {
        let interval = Duration::from_secs_f64(1. / f64::from(hz));
        let target = match self.next {
            Some(at) if hz == self.hz => at,
            _ => now,
        };
        // Small tolerance avoids alternate-frame skips at VBlank boundaries.
        if now + Duration::from_micros(650) < target {
            return false;
        }
        self.hz = hz;
        let following = target + interval;
        self.next = Some(if following <= now {
            now + interval
        } else {
            following
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_displays_preserve_independent_deadlines() {
        let t = Instant::now();
        let mut a = FrameClock::default();
        let mut b = FrameClock::default();
        let mut counts = [0, 0];
        for tick in 0..120 {
            let now = t + Duration::from_secs_f64(f64::from(tick) / 120.);
            counts[0] += i32::from(a.due(now, 60));
            counts[1] += i32::from(b.due(now, 120));
        }
        assert_eq!(counts, [60, 120]);
        assert!(a.due(t + Duration::from_secs(5), 60));
        assert!(!a.due(t + Duration::from_secs(5), 60));
    }
    #[test]
    fn idle_dock_does_not_limit_wallpaper_to_twenty_hz() {
        let mut clock = FrameClock::default();
        let start = Instant::now();
        let mut now = start;
        let mut frames = 0;
        while now < start + Duration::from_secs(2) {
            if clock.due(now, 60) {
                frames += 1;
            }
            now = clock.next.unwrap() + Duration::from_micros(320);
        }
        assert_eq!(frames, 120);
    }
    #[test]
    fn late_frame_skips_backlog_and_new_rate_takes_effect() {
        let mut clock = FrameClock::default();
        let start = Instant::now();
        assert!(clock.due(start, 60));
        assert!(!clock.due(start + Duration::from_millis(5), 60));
        let resumed = start + Duration::from_secs(20);
        assert!(clock.due(resumed, 60));
        assert!(!clock.due(resumed, 60));
        assert!(clock.due(resumed, 30));
        assert!(clock.next.unwrap() >= resumed + Duration::from_millis(33));
    }
}
