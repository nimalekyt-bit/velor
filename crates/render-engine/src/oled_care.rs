#[derive(Debug, Clone, Copy)]
pub struct OledCareState {
    pub idle_seconds: f32,
    pub dim_factor: f32,
    pub shift_x_px: f32,
    pub shift_y_px: f32,
}

impl Default for OledCareState {
    fn default() -> Self {
        Self {
            idle_seconds: 0.0,
            dim_factor: 1.0,
            shift_x_px: 0.0,
            shift_y_px: 0.0,
        }
    }
}

impl OledCareState {
    pub fn tick(&mut self, dt_sec: f32, is_idle: bool, max_dim: f32, max_shift: f32) {
        if is_idle {
            self.idle_seconds += dt_sec;
            if self.idle_seconds > 12.0 {
                self.dim_factor = max_dim.clamp(0.5, 1.0);
            }
            let phase = (self.idle_seconds / 180.0).floor();
            self.shift_x_px = (phase.sin()) * max_shift;
            self.shift_y_px = (phase.cos()) * max_shift;
        } else {
            self.idle_seconds = 0.0;
            self.dim_factor = 1.0;
        }
    }
}
