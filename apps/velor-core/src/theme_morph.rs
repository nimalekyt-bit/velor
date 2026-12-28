use config::ThemeConfig;

pub struct ThemeMorpher {
    displayed: ThemeConfig,
    initialized: bool,
}

impl ThemeMorpher {
    pub fn new() -> Self {
        Self {
            displayed: ThemeConfig::default(),
            initialized: false,
        }
    }

    pub fn step(&mut self, target: &ThemeConfig, dt: f32) -> (&ThemeConfig, bool) {
        if !self.initialized {
            self.displayed = target.clone();
            self.initialized = true;
            return (&self.displayed, false);
        }
        self.displayed.id.clone_from(&target.id);
        self.displayed.name.clone_from(&target.name);
        self.displayed.material = target.material;
        self.displayed.blur_radius = target.blur_radius;
        self.displayed.squircle_power = target.squircle_power;
        self.displayed.chromatic_aberration = target.chromatic_aberration;
        self.displayed.opacity_scale = target.opacity_scale;

        let k = (1.0 - (-12.0 * dt.clamp(0.001, 0.05)).exp()).clamp(0.0, 1.0);
        let mut active = false;
        active |= lerp_rgba(&mut self.displayed.tint_color, target.tint_color, k);
        active |= lerp_rgba(&mut self.displayed.rim_color, target.rim_color, k);
        active |= lerp_rgba(&mut self.displayed.accent_color, target.accent_color, k);
        active |= lerp_f32(&mut self.displayed.corner_radius, target.corner_radius, k);
        active |= lerp_f32(&mut self.displayed.refraction_ior, target.refraction_ior, k);
        active |= lerp_f32(
            &mut self.displayed.specular_strength,
            target.specular_strength,
            k,
        );
        (&self.displayed, active)
    }
}

fn lerp_f32(cur: &mut f32, target: f32, k: f32) -> bool {
    let diff = target - *cur;
    if diff.abs() < 0.002 {
        *cur = target;
        false
    } else {
        *cur += diff * k;
        true
    }
}

fn lerp_rgba(cur: &mut [f32; 4], target: [f32; 4], k: f32) -> bool {
    let mut moved = false;
    for i in 0..4 {
        moved |= lerp_f32(&mut cur[i], target[i], k);
    }
    moved
}
