//! Audio-driven material response shared by every surface. All envelopes use
//! elapsed seconds so monitor refresh rate does not change the response.
use config::{AnimationPreset, VelorConfig};

#[derive(Default)]
pub struct Response {
    pub input: f32,
    pub phase: f32,
    pub palette: [f32; 3],
    pub origin: f32,
    pub album: Option<[f32; 3]>,
    refresh: Option<std::time::Instant>,
    initialized: bool,
    icon_blend: f32,
    lifts: Vec<Lift>,
    settling: bool,
    pub energy: [f32; 4],
    pub header_energy: [f32; 4],
    front: f32,
    previous: f32,
    pulse: f32,
    floor: [f32; 3],
    crest: [f32; 3],
    pub repaint: bool,
    elapsed: f32,
    last: [f32; 4],
}

impl Response {
    pub fn sync(
        &mut self,
        dt: f32,
        cfg: &VelorConfig,
        apps: &[core_types::AppItem],
        accent: [f32; 4],
        idle: bool,
    ) {
        let music = cfg.sound_palette == "album" || cfg.sound_surface == "echo";
        if music
            && !idle
            && self
                .refresh
                .is_none_or(|t| t.elapsed().as_secs_f32() >= 1.05)
        {
            self.refresh = Some(std::time::Instant::now());
            let track = tray_widgets::media_smtc::read_now_playing().filter(|t| t.is_playing);
            self.album = track.as_ref().and_then(|t| t.art_accent);
            self.origin = track
                .as_ref()
                .and_then(|t| {
                    let title = t.title.trim().to_lowercase();
                    if title.chars().count() < 3 {
                        return None;
                    }
                    apps.iter().position(|app| {
                        app.primary_hwnd.is_some()
                            && matches_track(&app.title, &title, &t.artist, &app.exe_path)
                    })
                })
                .map_or(0.5, |idx| (idx as f32 + 0.5) / apps.len() as f32);
        }
        if !music || idle {
            self.refresh = None;
            self.album = None;
            self.origin = 0.5;
        }
        let base = [accent[0], accent[1], accent[2]];
        let target = match cfg.sound_palette.as_str() {
            "album" => self.album.unwrap_or(base),
            "custom" => cfg.sound_color,
            _ => base,
        };
        let k = if self.initialized {
            1. - (-dt * 3.8).exp()
        } else {
            1.
        };
        self.initialized = true;
        for (c, v) in self.palette.iter_mut().zip(target) {
            *c += (v.clamp(0., 1.) - *c) * k;
        }
    }
    pub fn update(&mut self, input: f32, bands: &[f32; 16], peak: f32, dt: f32, cfg: &VelorConfig) {
        self.input = input;
        self.icon_blend +=
            (f32::from(cfg.sound_icon_motion) - self.icon_blend) * (1. - (-dt * 10.).exp());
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
        // A crest travels outwards only after a measured onset. Time is in
        // seconds, independent of the monitor's refresh rate.
        if reduced || peak <= 0.015 {
            self.pulse = 0.;
            self.front = 0.;
        } else {
            if attack > 0.19
                && attack > self.previous + 0.055
                && (self.front > 0.45 || self.pulse < 0.04)
            {
                self.front = 0.;
                self.pulse = (attack * 1.6).min(1.);
            }
            let rate = cfg.sound_tempo.clamp(0.4, 2.);
            self.phase += dt * rate;
            self.front += dt * rate * (1.5 + 0.8 * self.energy[0]);
            self.pulse *= (-dt * 2.4).exp();
        }
        self.previous = attack;
        for (v, target) in self.header_energy.iter_mut().zip(self.energy) {
            let tau = if target > *v { 0.018 } else { 0.16 };
            *v += (target - *v) * (1. - (-dt / tau).exp());
            if peak <= 0.015 {
                *v = 0.;
            }
        }
        let now = self.light(cfg);
        self.elapsed += dt;
        let changed = (now != [0.; 4] && !reduced && cfg.sound_travel > 0.)
            || now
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
    pub fn wave(&self, x: f32) -> f32 {
        let d = 2. * (x - if self.initialized { self.origin } else { 0.5 }).abs() - self.front;
        self.pulse * (-d * d * 36.).exp()
    }
    pub fn glass(&self, cfg: &VelorConfig) -> [f32; 4] {
        let [r, g, b] = self.palette;
        let shift = if cfg.animation_preset == AnimationPreset::ReduceMotion {
            0.
        } else {
            (self.phase * 1.6).sin() * cfg.sound_travel.clamp(0., 2.)
        };
        [r, g, b, shift]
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

pub fn dock_active(g: &crate::state::VelorAppState) -> bool {
    let c = &g.config;
    let moving = c.sound_icon_motion
        && c.sound_bounce > 0.
        && c.animation_preset != AnimationPreset::ReduceMotion
        && g.cursor_local_dip.is_none()
        && g.dragging_index.is_none();
    g.sound.settling
        || g.audio_peak > 0.015
            && c.spectrum_strength > 0.
            && (c.audio_light || (c.audio_reactive_dock && (c.sound_surface != "off" || moving)))
}

#[derive(Default, Clone)]
struct Lift {
    offset: f32,
    velocity: f32,
}
impl Lift {
    fn advance(&mut self, target: f32, dt: f32) {
        // Exact critically damped response. Keep the velocity through beat changes.
        let omega = if target > self.offset { 47. } else { 29. };
        let d = self.offset - target;
        let v = self.velocity + omega * d;
        let decay = (-omega * dt).exp();
        self.offset = target + (d + v * dt) * decay;
        self.velocity = (self.velocity - omega * v * dt) * decay;
        if target == 0. && self.offset.abs() < 0.005 && self.velocity.abs() < 0.2 {
            *self = Self::default();
        }
    }
}
impl Response {
    fn lift_target(&self, c: &VelorConfig, x: f32) -> f32 {
        let drift = 0.5 + 0.5 * (x * std::f32::consts::TAU - self.phase * 3.).sin();
        let pulse = self.wave(x);
        let beat = self.energy[0];
        let motion = match c.sound_surface.as_str() {
            "gravity" => 6.2 * pulse + 3.4 * drift * beat,
            "mercury" => 3.5 * beat * (drift * std::f32::consts::PI).sin() + pulse,
            "echo" => 6. * pulse,
            "stardust" => self.energy[2] * drift.powi(3) * 4. + pulse,
            _ => 3.8 * pulse + 2.1 * drift * beat,
        };
        (motion * self.icon_blend * c.sound_bounce.clamp(0., 2.)).min(7.)
            * c.spectrum_strength.clamp(0., 1.4)
    }
    pub fn step_lifts(&mut self, c: &VelorConfig, count: usize, dt: f32, blocked: bool) {
        let was_active = self.lifts.iter().any(|v| v.offset != 0.);
        if c.animation_preset == AnimationPreset::ReduceMotion {
            self.lifts.clear();
            self.settling = was_active;
            return;
        }
        let on = !blocked && c.sound_icon_motion && c.audio_reactive_dock && self.energy != [0.; 4];
        self.settling = was_active;
        if !on && !was_active {
            return;
        }
        self.lifts.resize(count, Lift::default());
        for i in 0..count {
            let x = (i as f32 + 0.5) / count as f32;
            let target = if on { self.lift_target(c, x) } else { 0. };
            self.lifts[i].advance(target, dt.clamp(0., 0.05));
        }
    }
}

pub fn icon_position(
    g: &crate::state::VelorAppState,
    idx: usize,
    mut pos: [f32; 2],
    scale: f32,
) -> [f32; 2] {
    use core_types::DockPosition;
    let c = &g.config;
    let lift = g.sound.lifts.get(idx).map_or(0., |v| v.offset) * scale;
    match c.position {
        DockPosition::Bottom => pos[1] -= lift,
        DockPosition::Top => pos[1] += lift,
        DockPosition::Left => pos[0] += lift,
        DockPosition::Right => pos[0] -= lift,
    }
    pos
}

fn matches_track(window: &str, title: &str, artist: &str, path: &str) -> bool {
    let words = |s: &str| {
        s.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let name = format!(" {} ", words(window));
    let has = |s: &str| {
        let key = words(s);
        !key.is_empty() && name.contains(&format!(" {key} "))
    };
    let media = std::path::Path::new(path)
        .file_stem()
        .and_then(|v| v.to_str())
        .is_some_and(|v| {
            matches!(
                words(v).as_str(),
                "spotify"
                    | "яндекс музыка"
                    | "yandexmusic"
                    | "musicbee"
                    | "aimp"
                    | "vlc"
                    | "foobar2000"
            )
        });
    has(title) && (media || has(artist) || words(title).split_whitespace().count() >= 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn music_lift_is_refresh_independent_and_returns_to_rest() {
        let mut results = Vec::new();
        for hz in [60, 120, 240] {
            let mut lift = Lift::default();
            let dt = 1. / hz as f32;
            for _ in 0..hz / 20 {
                lift.advance(6., dt);
            }
            results.push(lift.offset);
            assert!(lift.offset > 0. && lift.offset < 6.);
            for _ in 0..hz {
                lift.advance(0., dt);
            }
            assert_eq!(lift.offset, 0.);
        }
        assert!(results.iter().all(|x| (x - results[0]).abs() < 0.001));
    }
    #[test]
    fn source_requires_words_and_context_for_short_names() {
        assert!(!matches_track(
            "Visual Studio Code",
            "code",
            "Artist",
            "Code.exe"
        ));
        assert!(!matches_track("Homepage", "home", "", "spotify.exe"));
        assert!(matches_track(
            "Артист — Дом",
            "дом",
            "Артист",
            "browser.exe"
        ));
        assert!(matches_track("Home — Spotify", "home", "", "spotify.exe"));
    }
    #[test]
    fn custom_palette_and_clock_follow_user_controls() {
        let mut c = VelorConfig {
            sound_palette: "custom".into(),
            sound_color: [0.8, 0.11, 0.4],
            sound_tempo: 2.,
            ..Default::default()
        };
        let mut r = Response::default();
        r.sync(0.01, &c, &[], [0.; 4], true);
        assert_eq!(r.palette, c.sound_color);
        for _ in 0..60 {
            r.update(0.6, &[0.4; 16], 0.6, 1. / 60., &c);
        }
        assert!((r.phase - 2.).abs() < 0.001);
        c.animation_preset = AnimationPreset::ReduceMotion;
        r.update(0.8, &[0.8; 16], 0.8, 0.01, &c);
        assert_eq!(r.glass(&c)[3], 0.);
        assert_eq!(r.wave(0.5), 0.);
    }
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
