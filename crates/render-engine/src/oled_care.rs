#[derive(Debug, Clone, Copy)]
pub struct OledCareState {
    pub idle_seconds: f32,
    pub orbit_seconds: f32,
    pub dim_factor: f32,
    pub shift_x_px: f32,
    pub shift_y_px: f32,
}

impl Default for OledCareState {
    fn default() -> Self {
        Self {
            idle_seconds: 0.0,
            orbit_seconds: 0.0,
            dim_factor: 1.0,
            shift_x_px: 0.0,
            shift_y_px: 0.0,
        }
    }
}

impl OledCareState {
    pub fn tick(
        &mut self,
        dt_sec: f32,
        enabled: bool,
        is_idle: bool,
        max_dim: f32,
        max_shift: f32,
    ) {
        let dt = dt_sec.clamp(0.0, 0.25);
        if !enabled {
            let restore = (dt * 6.0).min(1.0);
            self.idle_seconds = 0.0;
            self.dim_factor += (1.0 - self.dim_factor) * restore;
            self.shift_x_px += (0.0 - self.shift_x_px) * restore;
            self.shift_y_px += (0.0 - self.shift_y_px) * restore;
            return;
        }
        let clamped_shift = max_shift.clamp(0.0, 4.0);
        self.orbit_seconds += dt;
        self.shift_x_px = (self.orbit_seconds * 0.07).sin() * clamped_shift;
        self.shift_y_px = (self.orbit_seconds * 0.053).cos() * clamped_shift;

        if is_idle {
            self.idle_seconds += dt;
            let target_dim = if self.idle_seconds >= 30.0 {
                max_dim.clamp(0.55, 1.0)
            } else {
                1.0
            };
            let rate = (dt / 3.0).min(1.0);
            self.dim_factor += (target_dim - self.dim_factor) * rate;
        } else {
            self.idle_seconds = 0.0;
            let rate = (dt / 0.3).min(1.0);
            self.dim_factor += (1.0 - self.dim_factor) * rate;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oled_shift_is_bounded_and_dims_after_idle() {
        let mut s = OledCareState::default();
        for _ in 0..400 {
            s.tick(0.1, true, true, 0.80, 2.0);
            assert!(s.shift_x_px.abs() <= 2.001);
            assert!(s.shift_y_px.abs() <= 2.001);
        }
        assert!(
            s.dim_factor < 0.90,
            "expected dim after 40s idle, got {}",
            s.dim_factor
        );

        for _ in 0..10 {
            s.tick(0.1, true, false, 0.80, 2.0);
        }
        assert!(
            s.dim_factor > 0.95,
            "expected quick restore on interaction, got {}",
            s.dim_factor
        );
    }

    #[test]
    fn oled_disabled_resets_smoothly() {
        let mut s = OledCareState {
            idle_seconds: 50.0,
            orbit_seconds: 12.0,
            dim_factor: 0.75,
            shift_x_px: 1.5,
            shift_y_px: -1.5,
        };
        for _ in 0..15 {
            s.tick(0.1, false, true, 0.80, 2.0);
        }
        assert!((s.dim_factor - 1.0).abs() < 0.02);
        assert!(s.shift_x_px.abs() < 0.05);
        assert!(s.shift_y_px.abs() < 0.05);
    }
}
