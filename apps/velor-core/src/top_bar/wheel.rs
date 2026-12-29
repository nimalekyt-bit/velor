use config::{
    VelorConfig,
    schema::{BarWheel, PillWheel},
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    Volume(f32),
    Desktop(bool),
    Track(bool),
}
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Volume,
    Desktop,
    Track,
}
#[derive(Default)]
pub(super) struct Wheel {
    previous: Option<(bool, Target, Instant)>,
    partial: i32,
    discrete: Option<(Target, bool, Instant)>,
}

impl Wheel {
    pub fn take(
        &mut self,
        cfg: &VelorConfig,
        pill: bool,
        delta: i16,
        now: Instant,
    ) -> Option<Step> {
        let target = if pill {
            match cfg.island_wheel {
                PillWheel::Track => Some(Target::Track),
                PillWheel::Volume => Some(Target::Volume),
                PillWheel::Off => None,
            }
        } else {
            match cfg.top_bar_wheel {
                BarWheel::Volume => Some(Target::Volume),
                BarWheel::Desktops => Some(Target::Desktop),
                BarWheel::Off => None,
            }
        };
        let Some(target) = target else {
            *self = Self::default();
            return None;
        };
        if delta == 0 {
            return None;
        }
        // A precision pad can send many small deltas for one detent. Never
        // carry a fraction into a different target or the next gesture.
        if self.previous.is_none_or(|(zone, kind, t)| {
            zone != pill
                || kind != target
                || now.saturating_duration_since(t) > Duration::from_millis(300)
        }) {
            self.partial = 0;
        }
        self.previous = Some((pill, target, now));
        self.partial += i32::from(delta);
        let clicks = self.partial / 120;
        self.partial %= 120;
        if clicks == 0 {
            return None;
        }
        if target == Target::Volume {
            return Some(Step::Volume(clicks.clamp(-5, 5) as f32 * 0.04));
        }
        let up = clicks > 0;
        if self.discrete.is_some_and(|(kind, dir, t)| {
            kind == target
                && dir == up
                && now.saturating_duration_since(t) < Duration::from_millis(220)
        }) {
            return None;
        }
        self.discrete = Some((target, up, now));
        Some(if target == Target::Desktop {
            Step::Desktop(up)
        } else {
            Step::Track(up)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_wheel_input_never_leaks_between_zones_or_across_a_pause() {
        let mut wheel = Wheel::default();
        let cfg = VelorConfig::default();
        let t = Instant::now();
        assert_eq!(wheel.take(&cfg, false, 90, t), None);
        assert_eq!(wheel.take(&cfg, true, 30, t), None);
        assert_eq!(wheel.take(&cfg, false, 60, t), None);
        assert_eq!(wheel.take(&cfg, false, 60, t), Some(Step::Volume(0.04)));
        assert_eq!(wheel.take(&cfg, false, -240, t), Some(Step::Volume(-0.08)));
        assert_eq!(wheel.take(&cfg, true, 100, t), None);
        assert_eq!(wheel.take(&cfg, true, 20, t + Duration::from_secs(1)), None);
    }
    #[test]
    fn discrete_actions_limit_bursts_and_respect_both_off_switches() {
        let cfg = VelorConfig {
            top_bar_wheel: BarWheel::Desktops,
            ..Default::default()
        };
        let mut wheel = Wheel::default();
        let t = Instant::now();
        assert_eq!(wheel.take(&cfg, false, 120, t), Some(Step::Desktop(true)));
        assert_eq!(wheel.take(&cfg, false, 120, t), None);
        assert_eq!(wheel.take(&cfg, false, -120, t), Some(Step::Desktop(false)));
        assert_eq!(wheel.take(&cfg, true, -360, t), Some(Step::Track(false)));
        assert_eq!(
            wheel.take(&cfg, true, -120, t + Duration::from_millis(230)),
            Some(Step::Track(false))
        );
        let off = VelorConfig {
            top_bar_wheel: BarWheel::Off,
            island_wheel: PillWheel::Off,
            ..Default::default()
        };
        for pill in [false, true] {
            assert_eq!(wheel.take(&off, pill, 120, t), None);
        }
    }
}
