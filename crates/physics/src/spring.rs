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

    /// Advances the spring using clamped sub-stepping for framerate independence (60..480 Hz).
    pub fn step(&mut self, dt_sec: f32, params: SpringParams) -> bool {
        let clamped_dt = dt_sec.clamp(0.0, 0.05);
        if clamped_dt <= 0.0 {
            return !self.is_settled();
        }

        let sub_steps = if clamped_dt > 0.008 { 2 } else { 1 };
        let h = clamped_dt / sub_steps as f32;

        for _ in 0..sub_steps {
            let displacement = self.value - self.target;
            let force = -params.stiffness * displacement - params.damping * self.velocity;
            self.velocity += force * h;
            self.value += self.velocity * h;
        }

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
}
