//! Music is sampled once by the core. Both surfaces share the same clock,
//! source coordinate and phase; no retained particle buffers or random walks.
use super::{Cmd, Edge, Profile, VelorAppState};
use std::f32::consts::TAU;

pub(super) fn supported(mode: &str) -> bool {
    matches!(
        mode,
        "liquid" | "flow" | "gravity" | "aurora" | "stardust" | "mercury" | "echo"
    )
}

pub(super) struct Scene<'a> {
    pub e: &'a Edge,
    pub t: f32,
    pub gain: f32,
    pub rgb: [f32; 3],
    pub energy: [f32; 4],
    pub origin: f32,
    pub travel: f32,
    pub particles: f32,
    pub count: usize,
}
impl<'a> Scene<'a> {
    pub fn new(e: &'a Edge, p: &Profile, g: &VelorAppState) -> Self {
        let run = !p.reduced;
        let gain = (p.strength * p.alpha).min(1.4) * if run { 1. } else { 0.38 };
        Self {
            e,
            t: if run && g.config.sound_travel > 0. {
                g.sound.phase
            } else {
                0.
            },
            gain,
            rgb: g.sound.palette.map(|v| v.clamp(0., 1.)),
            energy: if e.header {
                g.sound.header_energy
            } else {
                g.sound.energy
            },
            origin: g.sound.origin.clamp(0., 1.),
            travel: if run {
                g.config.sound_travel.clamp(0., 2.)
            } else {
                0.
            },
            particles: g.config.sound_particles.clamp(0., 2.),
            count: g.apps.len().clamp(1, 18),
        }
    }
    fn power(&self) -> f32 {
        self.energy[0].max(self.energy[1]).max(self.energy[2])
    }
    fn alpha(&self, a: f32) -> f32 {
        (self.gain * a * if self.e.header { 0.87 } else { 0.80 }).clamp(0., 0.84)
    }
    fn color(&self, shift: f32, white: f32, a: f32) -> [f32; 4] {
        let rgb = std::array::from_fn::<f32, 3, _>(|i| {
            let c = self.rgb[i] + (self.rgb[(i + 1) % 3] - self.rgb[i]) * shift;
            c + (1. - c) * white
        });
        [rgb[0], rgb[1], rgb[2], self.alpha(a)]
    }
    fn glow(&self, q: &mut Vec<Cmd>, x: f32, y: f32, r: f32, c: [f32; 4]) {
        if c[3] < 0.002 && self.travel > 0. {
            return;
        }
        let [cx, cy] = self.e.point(x, y);
        q.push(Cmd::RadialGlow {
            cx,
            cy,
            r: r * self.e.scale,
            color: c,
        });
    }
    fn disk(&self, q: &mut Vec<Cmd>, x: f32, y: f32, r: f32, fill: [f32; 4]) {
        let [cx, cy] = self.e.point(x, y);
        q.push(Cmd::Circle {
            cx,
            cy,
            r: r * self.e.scale,
            fill,
        });
    }
    fn still(&self, normal: f32) -> f32 {
        if self.travel <= 0. {
            0.
        } else {
            normal * self.travel.min(1.)
        }
    }
    fn reach(&self, u: f32) -> f32 {
        self.e.span * (u - 0.5)
    }
    fn depth(&self) -> f32 {
        self.e.half_depth * 2.
    }
    pub fn paint(&self, mode: &str, q: &mut Vec<Cmd>, wave: impl Fn(f32) -> f32) {
        if self.e.span < 12. || self.gain <= 0. || self.power() < 0.001 {
            return;
        }
        q.reserve(64);
        match mode {
            "liquid" => self.liquid(q, wave),
            "flow" => self.flow(q),
            "gravity" => self.gravity(q, wave),
            "aurora" => self.curtain(q, wave),
            "stardust" => self.dust(q, false),
            "mercury" => self.mercury(q),
            "echo" => self.echo(q, wave),
            _ => {}
        }
    }
    // Light reflected into free margins. The host's bounds never change.
    pub fn spill(&self, mode: &str, q: &mut Vec<Cmd>) {
        let drive = self.power();
        if self.e.span < 12. || drive < 0.001 || self.gain <= 0. {
            return;
        }
        if mode == "stardust" {
            self.dust(q, true);
            return;
        }
        for i in 0..5 {
            let u = (i as f32 + 0.5) / 5.;
            let a = (self.t * 1.62 + u * TAU).cos();
            let x = self.reach(u + 0.037 * a * self.travel);
            let width = (self.e.span * 0.13).min(68.);
            self.glow(
                q,
                x,
                self.depth() - 10.,
                width,
                self.color(u, 0.1, drive * (0.15 + 0.08 * a)),
            );
        }
    }

    fn liquid(&self, q: &mut Vec<Cmd>, wave: impl Fn(f32) -> f32) {
        let [bass, mid, air, kick] = self.energy;
        let width = (self.e.span / 16.).clamp(12., 120.);
        for i in 0..17 {
            let u = i as f32 / 16.;
            let p = u * TAU * 1.65 - self.t * 1.38;
            let arc = (p.sin() + 0.35 * (p * 2.1 + self.t * 0.53).cos()) * 0.31;
            let front = self.still(wave(u));
            let x = self.reach(u);
            let y = self.depth()
                * (0.5 + arc * (0.6 + 0.46 * self.travel) + self.still(0.17 * bass * p.cos()));
            let power = 0.36 * bass + 0.44 * mid + 0.2 * air;
            let facing = 0.5 + 0.5 * (p + 0.74).sin();
            self.glow(
                q,
                x,
                y,
                width * 1.37,
                self.color(facing, 0.1, power * 0.34 + 0.16 * front),
            );
            self.glow(
                q,
                x,
                self.depth() - y,
                width * 0.77,
                self.color(1. - facing, 0.33, 0.23 * power * facing),
            );
            if i % 2 == 0 {
                let lip = if arc > 0. { self.depth() - 2. } else { 2. };
                let r = width * (0.34 + front * 0.18);
                self.glow(
                    q,
                    x,
                    lip,
                    r,
                    self.color(
                        facing,
                        0.77,
                        0.42 * facing * air + front * 0.52 + kick * 0.09,
                    ),
                );
            }
        }
    }
    fn flow(&self, q: &mut Vec<Cmd>) {
        let d = self.depth();
        for lane in 0..3 {
            let n = lane as f32;
            let t = self.t * (0.85 + n * 0.16) + TAU * n / 3.;
            let power = self.energy[lane] * 0.8 + self.power() * 0.2;
            let r = (self.e.span * 0.15).min(d * 3.8);
            for tail in (0..6).rev() {
                let k = tail as f32 / 6.;
                let f = t - k * 0.55;
                let u = 0.5 + 0.46 * f.sin() * (0.5 + 0.5 * self.travel.min(1.1));
                let x = self.reach(u);
                let y = d * (0.5 + 0.46 * (f * 2.0 + n).sin());
                let shift = n * 0.37;
                self.glow(
                    q,
                    x,
                    y,
                    r * (1. - k * 0.6),
                    self.color(shift, 0.08, power * 0.32 * (1. - k)),
                );
                if tail == 0 {
                    self.glow(q, x, y, d * 0.51, self.color(shift, 0.59, power * 0.48));
                    self.glow(
                        q,
                        x,
                        y,
                        4. + self.still(self.energy[3]) * 5.,
                        self.color(shift, 0.91, power * 0.8),
                    );
                }
            }
        }
    }
    fn gravity(&self, q: &mut Vec<Cmd>, wave: impl Fn(f32) -> f32) {
        let d = self.depth();
        let r = (self.e.span / self.count as f32).min(90.);
        for i in 0..self.count {
            let u = (i as f32 + 0.5) / self.count as f32;
            let v = (self.t * 2.3 - u * TAU).sin() * 0.5 + 0.5;
            let w = self.still(wave(u));
            let x = self.reach(u);
            let lift = (w * 0.55 + v * 0.25) * self.travel.min(1.25);
            let p = self.energy[i % 3] * 0.34 + self.energy[0] * (0.20 + 0.4 * v) + w * 0.42;
            self.glow(
                q,
                x,
                d * (1. - lift * 0.64),
                r * (0.7 + lift * 0.37),
                self.color(u, 0.08, p * 0.5),
            );
            self.glow(
                q,
                x,
                d * lift * 0.34,
                r * 0.48,
                self.color(u, 0.29, p * 0.68),
            );
            self.glow(q, x, d * 0.04, r * 0.21, self.color(u, 0.90, p * 0.85));
        }
    }
    fn curtain(&self, q: &mut Vec<Cmd>, wave: impl Fn(f32) -> f32) {
        let count = (self.e.span / 34.).clamp(12., 24.) as usize;
        let cell = self.e.span / count as f32;
        for i in 0..count {
            let u = (i as f32 + 0.5) / count as f32;
            let a = (u * TAU * 1.48 + self.t * 0.88).sin();
            let b = (u * TAU * 2.64 - self.t * 1.1).cos();
            let x = self.reach(u) + cell * self.travel * b * 0.25;
            let shift = (0.5 + a * 0.46).clamp(0., 1.);
            let focus = (a * 0.7 + b * 0.3).abs();
            let drive = self.energy[1] * 0.46 + self.energy[i % 3] * 0.32 + self.power() * 0.22;
            let y = self.depth() * (0.5 + 0.38 * b + 0.15 * a);
            self.glow(
                q,
                x,
                y,
                cell * 2.32,
                self.color(shift, 0., drive * (0.17 + 0.12 * focus)),
            );
            self.glow(
                q,
                x,
                self.depth() - y,
                cell * 1.24,
                self.color(1. - shift, 0.13, drive * (0.16 + 0.18 * focus)),
            );
            if i % 2 == 0 {
                self.glow(
                    q,
                    x,
                    y,
                    cell * 0.49,
                    self.color(
                        shift,
                        0.72,
                        drive * focus * 0.65 + self.still(wave(u)) * 0.31,
                    ),
                );
            }
        }
    }
    fn dust(&self, q: &mut Vec<Cmd>, outside: bool) {
        let count = ((self.e.span / 14.).clamp(10., 40.) * self.particles).round() as usize;
        let d = self.depth();
        let power = self.power();
        let halo = self.energy[2] * 0.8 + power * 0.2;
        for i in 0..count {
            let seed = i as f32 * 2.399_963_1;
            let age = (self.t * (0.26 + 0.07 * seed.cos()) + seed).rem_euclid(1.);
            let y = if outside {
                d + age * 32. * self.travel
            } else {
                age * d
            };
            let x = self.reach((seed * 0.28).fract()) + self.travel * (age * 3. + seed).sin() * 6.;
            let k = (age * std::f32::consts::PI).sin().powi(2);
            let size = 0.65 + (seed.sin() + 1.) * 0.45;
            self.disk(q, x, y, size, self.color(age, 0.58, k * halo * 1.3));
            if i % 3 == 0 {
                self.glow(
                    q,
                    x,
                    y,
                    6. + size * 3.,
                    self.color(age, 0.12, k * halo * 0.66),
                );
            }
        }
        if !outside {
            for i in 0..4 {
                let p = i as f32 * 0.25;
                let x = self.reach(p + 0.125 + 0.05 * (self.t + p * TAU).sin());
                self.glow(
                    q,
                    x,
                    d * 0.42,
                    self.e.span * 0.21,
                    self.color(p, 0., power * 0.19),
                );
            }
        }
    }
    fn mercury(&self, q: &mut Vec<Cmd>) {
        // The material shader owns the liquid surface. Only tint the reflected light here.
        for i in 0..3 {
            let u = i as f32 / 3. + 0.15;
            let x = self.reach(u + 0.07 * (self.t + u * 5.).sin());
            self.glow(
                q,
                x,
                self.depth() * 0.48,
                self.depth() * 1.32,
                self.color(u, 0.2, self.energy[i] * 0.17),
            );
        }
    }
    fn echo(&self, q: &mut Vec<Cmd>, wave: impl Fn(f32) -> f32) {
        let d = self.depth();
        let power = self.power();
        let cell = self.e.span / 22.;
        let source = self.origin;
        let src = self.reach(source);
        self.glow(
            q,
            src,
            d * 0.5,
            d * 2.1,
            self.color(0., 0.14, power * 0.29 + self.energy[3] * 0.23),
        );
        for i in 0..23 {
            let u = i as f32 / 22.;
            let dist = (u - source).abs();
            let travel = self.still(wave(u));
            let echo = (self.t * 2.4 - dist * 9.).cos() * 0.5 + 0.5;
            let level = 0.28 * power * echo.powi(4) + travel * 0.88;
            let x = self.reach(u);
            let y = d * (0.5 + 0.47 * (dist * TAU + self.t).sin());
            self.glow(q, x, y, cell * 1.75, self.color(dist, 0.18, level));
            self.glow(
                q,
                x,
                d - y,
                cell * 0.87,
                self.color(dist, 0.78, level * 0.83),
            );
        }
    }
}
