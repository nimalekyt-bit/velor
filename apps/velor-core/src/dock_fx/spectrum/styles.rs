//! A bright caustic sits inside the six-DIP safe strip. Broader glows sink
//! into the material behind the icons, leaving the running marks legible.
use super::{Cmd, Edge, Profile, Signal, SpectrumStyle};
use std::f32::consts::TAU;

impl Edge {
    pub(super) fn dot(&self, x: f32, y: f32, r: f32, fill: [f32; 4]) -> Cmd {
        let [cx, cy] = self.point(x, y);
        Cmd::Circle {
            cx,
            cy,
            r: r * self.scale,
            fill,
        }
    }
    fn reflection(&self, inset: f32) -> f32 {
        2. * self.half_depth - inset
    }
    pub(super) fn bloom(&self, x: f32, y: f32, r: f32, mut color: [f32; 4]) -> Cmd {
        let [cx, cy] = self.point(x, y);
        // A glow must fade all the way to zero before the bar edge, even at
        // fractional display scales and with the Windows taskbar transparent.
        let r = if self.header {
            r.min((y.min(2. * self.half_depth - y) - 0.8).max(0.1))
        } else {
            r
        };
        color[3] = color[3].min(if self.header { 0.20 } else { 0.31 });
        Cmd::RadialGlow {
            cx,
            cy,
            r: r * self.scale,
            color,
        }
    }
}

impl Profile {
    pub(super) fn illumination(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let slip = (s.motion((s.centroid + 1.) * 0.5) - 0.5) * 0.12;
        let count = if e.header { 9 } else { 7 };
        for i in 0..count {
            let u = (i as f32 + 0.5) / count as f32;
            let level = 0.54 * s.sample(u) + 0.29 * [s.bass, s.mid, s.air][i % 3] + 0.17 * s.peak;
            let x = e.span * ((u - 0.5) * 0.91 + slip);
            let y = if e.header {
                e.half_depth
            } else {
                e.half_depth * (1. + 0.78 * (u * TAU * 1.7 + s.motion(s.mid) * 2.).sin())
            };
            let r = (1. + 0.68 * s.motion(level)) * e.half_depth;
            out.push(e.bloom(x, y, r, self.tint(u, 0.27 * level.sqrt())));
        }
    }

    // The front edge of the wave catches white light. Its second surface
    // changes thickness with the spectrum and has a complementary tint.
    pub(super) fn waves(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let silk = self.style == SpectrumStyle::Silk;
        let phase = (s.motion(s.bass) - s.motion(s.air)) * 2.8;
        let sample = |u: f32| {
            let v = s.motion(s.sample(u));
            let t = TAU * u;
            let y = if silk {
                (t * 2.35 + phase + v * 1.7).sin() * (0.38 + v * 0.62)
            } else {
                0.63 * (t * 1.2 + phase).sin() + 0.37 * (v * 2. - 1.)
            };
            [(u - 0.5) * e.span, 3. + 1.38 * y]
        };
        let n = (e.span / 12.).clamp(18., 32.) as usize;
        let mut a = sample(0.);
        for i in 1..=n {
            let u = i as f32 / n as f32;
            let b = sample(u);
            let fold = ((a[1] + b[1]) * 0.5 - 3.) / 1.38;
            let power = (0.65 * s.sample(u) + 0.35 * s.peak).sqrt() * (4. * u * (1. - u)).sqrt();
            let mirror = |p: [f32; 2]| {
                [
                    p[0],
                    if silk {
                        6. - p[1]
                    } else {
                        e.reflection(1.6 + 0.64 * p[1])
                    },
                ]
            };
            let t = (u * 0.68 + 0.16 + 0.16 * fold).clamp(0., 1.);
            out.push(e.stroke(a, b, 2.95, self.tint(t, 0.26 * power)));
            out.push(e.stroke(a, b, 1.28, self.color(0.42 + 0.30 * fold, 0.93 * power)));
            out.push(e.stroke(mirror(a), mirror(b), 1.45, self.tint(1. - t, 0.86 * power)));
            if i % 2 == 1 {
                let y = if silk {
                    4. + 3. * (1. - fold.abs())
                } else {
                    b[1] + 4.
                };
                out.push(e.bloom(
                    b[0],
                    y,
                    7. + 10. * (1. - fold.abs()),
                    self.tint(t, power * 0.31),
                ));
            }
            a = b;
        }
    }

    pub(super) fn drops(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let orbit = self.style == SpectrumStyle::Orbit;
        let pitch = e.span / 16.;
        let shift = s.motion((1. + s.centroid) * 0.5) * 2. - 1.;
        for (i, &amp) in s.bands.iter().enumerate() {
            let u = i as f32 / 15.;
            let v = s.motion(amp);
            let light = (0.84 * amp + 0.16 * s.peak).sqrt();
            let phase = shift + v * 2.5 + u * TAU * 1.8;
            let x = (i as f32 - 7.5) * pitch + 0.30 * pitch * phase.cos();
            let y = if orbit {
                3. + 1.18 * phase.sin()
            } else {
                3. + 0.36 * phase.sin()
            };
            let r = if orbit {
                0.72 + 0.92 * v
            } else {
                0.76 + 1.62 * v
            };
            let tail = if orbit {
                0.40 * pitch * phase.sin()
            } else {
                pitch * (0.10 + 0.30 * v)
            };
            let target = if orbit { e.reflection(6. - y) } else { y };
            out.push(e.bloom(x, y, 6. + 10. * v, self.tint(u, 0.31 * light)));
            out.push(e.stroke([x - tail, y], [x, y], 1.9, self.tint(u, light * 0.4)));
            out.push(e.dot(x, y, r, self.tint(u, light)));
            out.push(e.dot(
                x - r * 0.19,
                y + r * 0.27,
                r * 0.52,
                self.color(0.88, light),
            ));
            if orbit {
                out.push(e.dot(x - tail, target, 1.2, self.tint(1. - u, light)));
            } else {
                out.push(e.dot(
                    x - tail * 0.61,
                    target,
                    0.38 * r,
                    self.tint(u, 0.54 * light),
                ));
            }
        }
    }

    pub(super) fn facets(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let prism = self.style == SpectrumStyle::Prism;
        let pitch = e.span / 16.;
        for (i, &amp) in s.bands.iter().enumerate() {
            let u = i as f32 / 15.;
            let v = s.motion(amp);
            let x = (i as f32 - 7.5) * pitch;
            let w = pitch * (0.16 + 0.31 * v);
            let light = (0.14 * s.peak + 0.86 * amp).sqrt();
            let bevel = 1.05 + 1.05 * v;
            let skew = (s.motion(s.air) - 0.5) * w * 0.75;
            let a = [x - w, 3.];
            let b = [x + skew, 3. + bevel];
            let c = [x + w, 3.];
            let d = [x - skew, 3. - bevel];
            let tint = |t, l| {
                if prism {
                    self.rainbow(t, l)
                } else {
                    self.tint(t, l)
                }
            };
            out.push(e.bloom(x, 6., pitch.min(42.), tint(u, 0.29 * light)));
            out.push(e.stroke(a, c, 2.2 * bevel, tint(u, 0.29 * light)));
            out.push(e.stroke(a, b, 1.35, self.color(0.63, 0.93 * light)));
            out.push(e.stroke(b, c, 1.2, tint(u + 0.1, 0.96 * light)));
            out.push(e.stroke(c, d, 1., tint(u + 0.2, 0.69 * light)));
            out.push(e.stroke(d, a, 0.8, tint(u, 0.46 * light)));
            out.push(e.stroke(
                [x - w, e.reflection(1.7)],
                [x + w, e.reflection(1.9 + v)],
                1.6,
                tint(u, 0.61 * light),
            ));
        }
    }

    pub(super) fn flares(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let wings = self.style == SpectrumStyle::Wings;
        let offset = (s.motion((1. + s.centroid) * 0.5) - 0.5) * 0.31;
        for side in [-1., 1.] {
            let extent = if wings {
                0.22 + 0.27 * s.motion(s.bass)
            } else {
                0.13 + 0.20 * s.motion(s.peak)
            };
            let point = |f: f32| {
                let origin = if wings { 0. } else { offset };
                let x = e.span * (origin + side * f * extent);
                let y = if wings {
                    1.62 + f * f * 2.73
                } else {
                    1.62 + 2.73 * (1. - f * f).sqrt()
                };
                [x, y]
            };
            for n in 0..15 {
                let f = n as f32 / 15.;
                let a = point(f);
                let b = point((n + 1) as f32 / 15.);
                let tone = s.sample(if side < 0. { f } else { 1. - f });
                let lift = if wings { 0.3 + 0.7 * f } else { 1. - 0.75 * f };
                let power = (tone * 0.63 + s.peak * 0.37).sqrt() * lift;
                let hue = (side * f + 1.) * 0.5;
                out.push(e.stroke(a, b, 3., self.tint(hue, 0.38 * power)));
                out.push(e.stroke(a, b, 1.32, self.color(0.59, power)));
                let echo = |p: [f32; 2]| {
                    [
                        p[0],
                        if wings {
                            e.reflection(6. - p[1])
                        } else {
                            6. - p[1]
                        },
                    ]
                };
                out.push(e.stroke(echo(a), echo(b), 1.23, self.tint(1. - hue, 0.89 * power)));
                if n % 2 == 0 {
                    out.push(e.bloom(b[0], b[1], 10. + 18. * lift, self.tint(hue, 0.31 * power)));
                }
            }
            let [x, y] = point(1.);
            out.push(e.dot(x, y, 1.36, self.color(0.85, s.peak.sqrt())));
        }
    }
}
