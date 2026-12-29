use super::{Cmd, Edge, Profile, Signal, SpectrumStyle};
use std::f32::consts::TAU;
impl Profile {
    pub(super) fn tint(&self, t: f32, energy: f32) -> [f32; 4] {
        let cold = [0.44, 0.99, 0.87];
        let warm = [0.82, 0.61, 1.0];
        let mut result = self.color(0.16, energy);
        let mix = (t * 1.6 - 0.3).clamp(0., 1.);
        for k in 0..3 {
            result[k] = result[k] * 0.36 + 0.64 * (cold[k] + mix * (warm[k] - cold[k]));
        }
        result
    }
    pub(super) fn rainbow(&self, t: f32, l: f32) -> [f32; 4] {
        let mut color = self.tint(t, l);
        for (i, p) in [0., -2.0944, 2.0944].into_iter().enumerate() {
            color[i] = 0.28 * color[i] + 0.42 + 0.30 * (t * TAU * 0.84 + p).cos();
        }
        color
    }
    fn header_point(
        &self,
        [i, k]: [usize; 2],
        [amp, pitch, bass, air, mid]: [f32; 5],
        [t, v, phase]: [f32; 3],
    ) -> (f32, f32) {
        let f = TAU * t;
        let j = k as f32;
        let u = 2. * t - 1.;
        let env = 1. - u * u;
        match self.style {
            SpectrumStyle::Silk => (
                u,
                env * (f * (1.25 + j * 0.34) + phase + 1.6 * (bass - air) + v).sin()
                    * (0.2 + 0.48 * v + 0.29 * amp),
            ),
            SpectrumStyle::Tide => (
                u,
                env * (1.24 * v - 0.53 + 0.27 * (f * 1.5 + phase).sin() - 0.31 * j),
            ),
            SpectrumStyle::Halo | SpectrumStyle::Orbit => {
                let a = f + phase;
                let rx = 0.47 + 0.26 * amp + 0.12 * j;
                let ry = 0.19 + 0.19 * j + 0.26 * [bass, mid, air][k];
                let tilt = if self.style == SpectrumStyle::Orbit {
                    (j - 1.) * 0.51 * (0.43 + mid)
                } else {
                    0.06 * pitch
                };
                (rx * a.cos() + pitch * 0.05, ry * a.sin() + tilt * a.cos())
            }
            SpectrumStyle::Pearls => (
                u,
                (v - 0.45) * (f * 1.75 + phase).cos() * 1.27 + (j - 1.) * 0.16,
            ),
            SpectrumStyle::Wings => {
                let z = u.abs();
                let flare = (z * 3.1 - 0.5 + bass * 0.86 + j * 0.43).sin();
                (
                    u * (0.46 + 0.54 * bass),
                    flare * (0.23 + 0.7 * v) * (1. - 0.25 * z) - j * 0.21,
                )
            }
            SpectrumStyle::Prism => (
                u,
                env * (f * 1.86 + phase).cos() * (0.35 + 0.55 * v) + (j - 1.) * 0.15,
            ),
            SpectrumStyle::Crystal => (
                u,
                if i.is_multiple_of(2) {
                    0.
                } else {
                    (1. - j) * (0.12 + 0.85 * v)
                },
            ),
        }
    }
    pub(super) fn header_light(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let amp = s.motion(s.peak);
        let pitch = s.motion((s.centroid + 1.) * 0.5) - 0.5;
        let bass = s.motion(s.bass);
        let air = s.motion(s.air);
        let mid = s.motion(s.mid);
        let depth = (e.half_depth - 3.6).min(10.);
        let half = e.span * 0.474;
        let n = if self.style == SpectrumStyle::Crystal {
            32
        } else {
            34
        };
        let mut prev = [[0.; 2]; 2];
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let sample = s.sample(t);
            let v = s.motion(sample);
            let env = 4. * t * (1. - t);
            let energy = (0.64 * sample + 0.36 * s.peak).sqrt() * (0.44 + 0.56 * env);
            let mut pts = [[0.; 2]; 2];
            for (k, pt) in pts.iter_mut().enumerate() {
                let j = k as f32;
                let phase = TAU * (pitch * 0.48 + 0.17 * mid + j * 0.23);
                let layer = if matches!(self.style, SpectrumStyle::Crystal | SpectrumStyle::Orbit) {
                    k * 2
                } else {
                    k
                };
                let (x, y) =
                    self.header_point([i, layer], [amp, pitch, bass, air, mid], [t, v, phase]);
                *pt = [
                    x.clamp(-1., 1.) * half,
                    e.half_depth + depth * y.clamp(-1., 1.),
                ];
            }
            if i > 0 {
                self.segment(e, out, prev, pts, t, v, energy);
            }
            prev = pts;
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn segment(
        &self,
        e: &Edge,
        out: &mut Vec<Cmd>,
        prev: [[f32; 2]; 2],
        p: [[f32; 2]; 2],
        t: f32,
        v: f32,
        level: f32,
    ) {
        let [x, y] = p[0];
        let cold = self.tint(t, level);
        let warm = self.tint(1. - t, level * 0.73);
        let white = self.color(0.67, level * 0.95);
        match self.style {
            SpectrumStyle::Crystal | SpectrumStyle::Prism => {
                let prismatic = self.style == SpectrumStyle::Prism;
                let face = if prismatic {
                    self.rainbow(t, 0.42 * level)
                } else {
                    self.tint(t, 0.36 * level)
                };
                let lip = if prismatic {
                    self.rainbow(t + 0.13, level)
                } else {
                    white
                };
                out.push(e.stroke(prev[0], p[0], 4.7, face));
                out.push(e.stroke(prev[0], p[0], 1.18, lip));
                out.push(e.stroke(
                    prev[1],
                    p[1],
                    1.58,
                    if prismatic {
                        self.rainbow(t, level)
                    } else {
                        cold
                    },
                ));
            }
            SpectrumStyle::Pearls => {
                let r = 0.82 + v * 1.64;
                out.push(e.bloom(x, y, 5. + 6. * v, cold));
                out.push(e.stroke(prev[0], p[0], r * 0.71, self.tint(t, level * 0.31)));
                out.push(e.dot(x, y, r, self.color(0.55, level)));
            }
            SpectrumStyle::Orbit | SpectrumStyle::Halo => {
                let orbit = self.style == SpectrumStyle::Orbit;
                let facing = (t * TAU + v * 1.4).cos() * 0.5 + 0.5;
                out.push(e.stroke(
                    prev[0],
                    p[0],
                    3.4 + 1.2 * facing,
                    self.tint(t, 0.26 * level),
                ));
                out.push(e.stroke(
                    prev[0],
                    p[0],
                    0.94 + facing,
                    self.color(0.26 + 0.63 * facing, level),
                ));
                if orbit && ((t * 34.).round() as usize).is_multiple_of(6) {
                    out.push(e.dot(p[1][0], p[1][1], 1.65, white));
                } else {
                    out.push(e.stroke(prev[1], p[1], 1.25, warm));
                }
            }
            SpectrumStyle::Silk | SpectrumStyle::Tide | SpectrumStyle::Wings => {
                let fold = ((p[0][1] - p[1][1]) / e.half_depth).abs().min(1.);
                let w = 2.45 + 2.65 * fold;
                let light = 0.35 + 0.62 * (1. - fold);
                out.push(e.stroke(prev[0], p[0], w, self.tint(t, level * 0.32)));
                out.push(e.stroke(prev[0], p[0], 1.14, self.color(light, level)));
                out.push(e.stroke(prev[1], p[1], 1.75, warm));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backdrop_highlights_fade_before_top_and_bottom_edges() {
        let e = Edge {
            center: [315., 16.],
            position: super::super::DockPosition::Bottom,
            scale: 1.25,
            span: 315.,
            half_depth: 12.8,
            header: true,
        };
        for style in [
            SpectrumStyle::Crystal,
            SpectrumStyle::Orbit,
            SpectrumStyle::Tide,
            SpectrumStyle::Wings,
            SpectrumStyle::Silk,
            SpectrumStyle::Pearls,
            SpectrumStyle::Prism,
            SpectrumStyle::Halo,
        ] {
            let p = Profile {
                style,
                accent: [0.25, 0.67, 0.98],
                alpha: 1.,
                strength: 1.5,
                reduced: false,
            };
            let mut cmds = Vec::new();
            p.render(&e, &[1.; 16], 1., &mut cmds);
            for cmd in cmds {
                if let Cmd::RadialGlow { cy, r, .. } = cmd {
                    assert!(cy - r > 0. && cy + r < 32.);
                }
            }
        }
    }
}
