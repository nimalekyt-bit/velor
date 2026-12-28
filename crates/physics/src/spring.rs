use config::SpringTuning;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    pub stiffness: f32,
    pub damping: f32,
}

impl From<SpringTuning> for SpringParams {
    fn from(value: SpringTuning) -> Self {
        Self {
            stiffness: value.stiffness,
            damping: value.damping,
        }
    }
}

impl Default for SpringParams {
    fn default() -> Self {
        Self {
            stiffness: 320.0,
            damping: 26.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
}

impl Spring {
    #[must_use]
    pub const fn new(initial: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Exact solution of the damped oscillator over a frame. Even at 20 Hz
    /// a heavily damped spring cannot reverse direction through numerical error.
    pub fn step(&mut self, dt_sec: f32, params: SpringParams) -> bool {
        let dt = dt_sec.clamp(0.0, 0.05);
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        if dt <= 0.0 {
            return true;
        }
        let k = params.stiffness;
        let decay = params.damping * 0.5;
        let disc = decay * decay - k;
        let (c, s) = if disc.abs() < 0.0001 {
            let e = (-decay * dt).exp();
            (e, e * dt)
        } else if disc < 0.0 {
            let w = (-disc).sqrt();
            let (sin, cos) = (w * dt).sin_cos();
            let e = (-decay * dt).exp();
            (e * cos, e * sin / w)
        } else {
            let w = disc.sqrt();
            let a = ((-decay + w) * dt).exp();
            let b = ((-decay - w) * dt).exp();
            ((a + b) * 0.5, (a - b) * 0.5 / w)
        };
        let x = self.value - self.target;
        let v = self.velocity;
        self.value = self.target + x * c + (v + decay * x) * s;
        self.velocity = v * c - (k * x + decay * v) * s;

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }

    #[must_use]
    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.005 && self.velocity.abs() < 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_to_target() {
        let mut s = Spring::new(0.0);
        s.set_target(100.0);
        let params = SpringParams::default();
        for _ in 0..180 {
            s.step(1.0 / 120.0, params);
        }
        assert!((s.value - 100.0).abs() < 0.05);
    }

    #[test]
    fn motion_agrees_at_different_refresh_rates() {
        for damping in [13.5, 40.0, 80.0] {
            let simulate = |hz: u32| {
                let mut spring = Spring::new(0.0);
                spring.set_target(100.0);
                spring.velocity = 120.0;
                for _ in 0..hz / 10 {
                    spring.step(
                        1.0 / hz as f32,
                        SpringParams {
                            stiffness: 400.0,
                            damping,
                        },
                    );
                }
                spring
            };
            let reference = simulate(480);
            for hz in [20, 60, 120, 240] {
                let actual = simulate(hz);
                assert!((actual.value - reference.value).abs() < 0.002);
                assert!((actual.velocity - reference.velocity).abs() < 0.025);
            }
        }
    }

    #[test]
    fn reduced_motion_stays_monotone_during_frame_drops() {
        let mut s = Spring::new(0.0);
        s.set_target(1.0);
        for _ in 0..30 {
            let was = s.value;
            s.step(
                0.05,
                SpringParams {
                    stiffness: 1200.0,
                    damping: 80.0,
                },
            );
            assert!((was..=1.0).contains(&s.value));
        }
        assert!(s.is_settled());
    }
}
