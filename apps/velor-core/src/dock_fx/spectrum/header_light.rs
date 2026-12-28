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
        let depth = (e.half_depth - 3.).min(10.);
        let half = e.span * 0.49;
        let lens = matches!(self.style, SpectrumStyle::Halo | SpectrumStyle::Orbit);
        let strands = if self.style == SpectrumStyle::Tide {
            2
        } else {
            3
        };
        let n = if self.style == SpectrumStyle::Crystal {
            32
        } else {
            36
        };
        let mut prev = [[0.; 2]; 3];
        for i in 0..=n {
            let t = i as f32 / n as f32;

            let sample = s.sample(t);
            let v = s.motion(sample);
            let env = 4. * t * (1. - t);
            let energy = (0.67 * sample + 0.33 * s.peak).sqrt() * (0.4 + 0.6 * env);
            for (k, prior) in prev.iter_mut().enumerate().take(strands) {
                let j = k as f32;
                let phase = TAU * (pitch * 0.46 + 0.17 * mid + j * 0.14);

                let (x, y) = self.header_point([i, k], [amp, pitch, bass, air, mid], [t, v, phase]);
                let point = [x * half, e.half_depth + depth * y.clamp(-1., 1.)];
                let mut tint = self.tint((x + 1.) * 0.5, energy * (1.3 - j * 0.21));
                if self.style == SpectrumStyle::Prism {
                    tint[..3].copy_from_slice(
                        &[[0.99, 0.5, 0.65], [0.46, 0.98, 0.82], [0.55, 0.68, 1.]][k],
                    );
                }
                if i > 0 && self.style != SpectrumStyle::Pearls {
                    out.push(e.stroke(*prior, point, if k == 0 { 1.95 } else { 1.25 }, tint));
                }
                if (self.style == SpectrumStyle::Pearls && k == 0)
                    || (lens && i == 0)
                    || (self.style == SpectrumStyle::Crystal && k == 1 && i % 4 == 1)
                {
                    let [cx, cy] = e.point(point[0], point[1]);
                    out.push(Cmd::Circle {
                        cx,
                        cy,
                        r: e.scale * (0.6 + 1.78 * v),
                        fill: tint,
                    });
                    out.push(Cmd::Circle {
                        cx: cx - e.scale * 0.35,
                        cy: cy - e.scale * 0.49,
                        r: e.scale * (0.3 + 0.52 * v),
                        fill: self.color(0.98, energy),
                    });
                }
                *prior = point;
            }
        }
    }
}
