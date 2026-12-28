//! Audio-driven material response shared by every surface. All envelopes use
//! elapsed seconds so monitor refresh rate does not change the response.
use config::{AnimationPreset, VelorConfig};

#[derive(Default)]
pub struct Response {
    pub input: f32,
    pub energy: [f32; 4],
    floor: [f32; 3],
    crest: [f32; 3],
    pub repaint: bool,
    elapsed: f32,
    last: [f32; 4],
}

impl Response {
    pub fn update(&mut self, input: f32, bands: &[f32; 16], peak: f32, dt: f32, cfg: &VelorConfig) {
        self.input = input;
        let dt = dt.clamp(0.001, 0.1);
        let mut attack = 0_f32;
        let reduced = cfg.animation_preset == AnimationPreset::ReduceMotion;
        for (i, range) in [0..5, 5..11, 11..16].into_iter().enumerate() {
            let level = bands[range].iter().copied().fold(0., f32::max);
            let rise = (level - self.floor[i]).max(0.);
            self.floor[i] += (level - self.floor[i]) * (1. - (-dt * 4.2).exp());
            self.crest[i] = level.max(self.crest[i] * (-dt * 0.54).exp());
            let norm = rise / self.crest[i].max(0.17);
            attack = attack.max(norm * level.min(0.35) * 3.);
            self.energy[i] = if level < 0.008 {
                0.
            } else {
                (0.62 * level + 0.41 * norm + 0.24 * level / self.crest[i].max(0.32)).min(1.)
            };
        }
        self.energy[3] = attack.max(self.energy[3] * (-dt * 8.).exp()).min(1.);
        if peak <= 0.015 {
            self.energy = [0.; 4];
        }
        if reduced {
            self.energy[3] = 0.;
        }
        let now = self.light(cfg);
        self.elapsed += dt;
        let changed = now
            .iter()
            .zip(self.last)
            .any(|(x, y)| (x - y).abs() > 0.009);
        let stop = now == [0.; 4] && self.last != now;
        self.repaint = stop || (changed && self.elapsed >= 1. / 30.);
        if self.repaint {
            self.elapsed = 0.;
            self.last = now;
        }
    }
    pub fn light(&self, cfg: &VelorConfig) -> [f32; 4] {
        self.scaled(cfg, cfg.audio_light)
    }
    pub fn scaled(&self, cfg: &VelorConfig, on: bool) -> [f32; 4] {
        if !on {
            return [0.; 4];
        }
        let gain = cfg.spectrum_strength.clamp(0., 2.)
            * if cfg.animation_preset == AnimationPreset::ReduceMotion {
                0.24
            } else {
                1.
            };
        self.energy.map(|v| (v * gain).clamp(0., 1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attacks_subside_and_silence_clears_every_surface() {
        let mut r = Response::default();
        let mut c = VelorConfig::default();
        for (group, index) in [2, 7, 14].into_iter().enumerate() {
            let mut bands = [0.; 16];
            bands[index] = 0.5;
            r.update(0.6, &bands, 0.5, 0.04, &c);
            assert!(r.energy[3] > 0.7 && r.energy[group] > 0.7);
            for _ in 0..100 {
                r.update(0.6, &bands, 0.5, 0.016, &c);
            }
            assert!(r.energy[3] < 0.02);
            assert_eq!(r.energy[(group + 1) % 3], 0.);
            r.update(0., &[0.; 16], 0., 0.01, &c);
            assert!(r.repaint);
            assert_eq!(r.energy, [0.; 4]);
        }
        c.audio_light = false;
        r.update(1., &[1.; 16], 1., 0.03, &c);
        assert_eq!(r.light(&c), [0.; 4]);
        assert_ne!(r.scaled(&c, true), [0.; 4]);
    }
}
