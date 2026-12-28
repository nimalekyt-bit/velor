//! Optical motifs. Each is a function of the measured frame only. A sustained
//! note holds its shape, a transient changes it, and silence leaves no trace.
use super::{Cmd, Edge, Profile, Signal, SpectrumStyle};

impl Edge {
    fn dot(&self, x: f32, y: f32, r: f32, fill: [f32; 4]) -> Cmd {
        let [cx, cy] = self.point(x, y);
        Cmd::Circle {
            cx,
            cy,
            r: r * self.scale,
            fill,
        }
    }
    fn reflection(&self, inset: f32) -> f32 {
        if self.header {
            inset
        } else {
            2. * self.half_depth - inset
        }
    }
}

impl Profile {
    // A small number of translucent, broad gradients projects the three
    // registers into the material. Their opacity falls off before icon centres.
    pub(super) fn illumination(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let slip = (s.motion((s.centroid + 1.) * 0.5) - 0.5) * 0.16;
        for (i, level) in [s.bass, s.mid, s.air].into_iter().enumerate() {
            let x = e.span * ((i as f32 - 1.) * 0.31 + slip);
            let motion = s.motion(level);
            let radius = (e.half_depth * 1.95).min(e.span * 0.275) * (0.68 + 0.75 * motion);
            let y = if i == 1 { e.reflection(0.) } else { 0. };
            let [cx, cy] = e.point(x, y);
            let color = self.tint(
                i as f32 * 0.5,
                level.sqrt() * if e.header { 0.20 } else { 0.31 },
            );
            out.push(Cmd::RadialGlow {
                cx,
                cy,
                r: radius * e.scale,
                color,
            });
        }
    }

    // Tide lifts the entire meniscus. Silk folds a second thread through it.
    pub(super) fn waves(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let silk = self.style == SpectrumStyle::Silk;
        let phase = (s.motion(s.bass) - s.motion(s.air)) * 2.8;
        let fold = |t: f32| {
            let x = (t - 0.5) * e.span;
            let v = s.motion(s.sample(t));
            let swell = (t * 9.425 + phase).sin();
            let y = if silk {
                3. + (t * 15.708 + phase + v * 2.).sin() * (0.6 + 1.1 * v)
            } else {
                1.25 + v * 2.6 + 0.85 * (swell + 1.) * 0.5
            };
            [x, y]
        };
        let mut a = fold(0.);
        let segments = (e.span / 14.).clamp(16., 36.) as usize;
        for i in 1..=segments {
            let t = i as f32 / segments as f32;
            let b = fold(t);
            let energy = s.sample(t) * 0.72 + s.peak * 0.28;
            let intensity = energy.sqrt();
            out.push(e.stroke(a, b, 2.4, self.color(0., 0.42 * intensity)));
            out.push(e.stroke(a, b, 1.2, self.tint(t, 0.96 * intensity)));
            let mirror = |p: [f32; 2]| {
                [
                    p[0],
                    if silk {
                        6. - p[1]
                    } else {
                        e.reflection(1. + 0.55 * p[1])
                    },
                ]
            };
            out.push(e.stroke(
                mirror(a),
                mirror(b),
                0.9,
                self.tint(1. - t, 0.65 * intensity),
            ));
            a = b;
        }
    }

    // Pearls refract light into nested highlights. Orbit follows a pair
    // of opposed paths whose centres shift with the dominant pitch.
    pub(super) fn drops(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let orbit = self.style == SpectrumStyle::Orbit;
        let pitch = e.span / 16.;
        let shift = (s.motion((1. + s.centroid) * 0.5) - 0.5) * 2.;
        for (i, &amp) in s.bands.iter().enumerate() {
            let v = s.motion(amp);
            let light = amp.sqrt();
            let x = (i as f32 - 7.5) * pitch;
            if orbit {
                let phase = shift + v * 3. + i as f32 * 0.62;
                let dx = phase.cos() * pitch * 0.39;
                let dy = phase.sin() * 1.36;
                let bright = self.color(0.6, light);
                out.push(e.stroke(
                    [x - dx, 3. - dy],
                    [x + dx, 3. + dy],
                    1.3,
                    self.color(0., 0.7 * light),
                ));
                out.push(e.dot(x + dx, 3. + dy, 1.45, bright));
                out.push(e.dot(
                    x - dx,
                    e.reflection(3. - dy),
                    1.1,
                    self.color(0.2, 0.9 * light),
                ));
            } else {
                let r = 0.55 + v * 1.55;
                let cx = x + pitch * 0.27 * (v - 0.5);
                out.push(e.dot(cx, 3., r * 1.35, self.color(0., 0.37 * light)));
                out.push(e.dot(cx, 3., r, self.color(0.27, 0.95 * light)));
                out.push(e.dot(
                    cx - r * 0.28,
                    3. + r * 0.30,
                    r * 0.42,
                    self.color(0.91, light),
                ));
                let span = 0.4 * pitch * v;
                out.push(e.stroke(
                    [cx - span, 1.35],
                    [cx + span, 1.35],
                    0.85,
                    self.color(0.5, light * 0.75),
                ));
            }
        }
    }

    // Crystal is a chain of paired bevels. Prism splits their highlights
    // into spectral colours with a clear bias toward the selected accent.
    pub(super) fn facets(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let pitch = e.span / 16.;
        for (i, &amp) in s.bands.iter().enumerate() {
            let v = s.motion(amp);
            let x = (i as f32 - 7.5) * pitch;
            let width = pitch * (0.12 + 0.365 * v);
            let light = amp.sqrt();
            let mut c = self.tint(i as f32 / 15., 0.95 * light);
            if self.style == SpectrumStyle::Prism {
                let hue = i as f32 * 0.33 + s.motion(s.mid) * 0.89;
                for (j, phase) in [0., 2.0944, 4.1888].into_iter().enumerate() {
                    c[j] = 0.39 * c[j] + 0.305 * (1. + (hue + phase).cos());
                }
                let x0 = x - width;
                let x1 = x + width;
                let mut bloom = c;
                bloom[3] *= 0.36;
                out.push(e.stroke([x0, 3.], [x1, 3.], 5.4, bloom));
                out.push(e.stroke([x0, 1.4], [x1, 1.4 + 3. * v], 1.95, c));
                out.push(e.stroke(
                    [x0, e.reflection(1.5 + 2.8 * v)],
                    [x1, e.reflection(1.5)],
                    0.95,
                    c,
                ));
            } else {
                let a = [x - width, 1.55];
                let b = [x + (s.motion(s.air) - 0.5) * width, 2.0 + 2.5 * v];
                let d = [x + width, 1.55];
                out.push(e.stroke(a, b, 2.8, self.color(0., light * 0.33)));
                out.push(e.stroke(b, d, 2.8, self.color(0., light * 0.33)));
                out.push(e.stroke(a, b, 1.55, c));
                out.push(e.stroke(b, d, 1.1, self.color(0.61, light)));
                out.push(e.stroke([a[0], e.reflection(1.5)], [d[0], e.reflection(1.5)], 0.9, c));
            }
        }
    }

    // Bass powers the expanding pair of wings. Halo follows the spectral
    // centre of mass, brightest at the leading edge of each reflection.
    pub(super) fn flares(&self, e: &Edge, s: &Signal, out: &mut Vec<Cmd>) {
        let wings = self.style == SpectrumStyle::Wings;
        let offset = (s.motion((1. + s.centroid) * 0.5) - 0.5) * 0.31;
        for side in [-1., 1.] {
            let extent = if wings {
                0.22 + 0.27 * s.motion(s.bass)
            } else {
                0.13 + 0.20 * s.motion(s.peak)
            };
            let origin = if wings { 0. } else { offset };
            let point = |f: f32| {
                let x = e.span * (origin + side * f * extent);
                let y = if wings {
                    1.6 + f * f * 2.8
                } else {
                    1.65 + 2.7 * (1. - f * f)
                };
                [x, y]
            };
            for n in 0..16 {
                let f = n as f32 / 16.;
                let a = point(f);
                let b = point(f + 1. / 16.);
                let tone = s.sample(if side < 0. { f } else { 1. - f });
                let taper = if wings { 0.4 + 0.6 * f } else { 1. - 0.84 * f };
                let light = (tone * 0.65 + s.peak * 0.35).sqrt() * taper;
                out.push(e.stroke(a, b, 3., self.color(0., 0.56 * light)));
                out.push(e.stroke(a, b, 1.35, self.tint((side * f + 1.) * 0.5, light)));
                let echo = |p: [f32; 2]| [p[0], e.reflection(6. - p[1])];
                out.push(e.stroke(echo(a), echo(b), 1.2, self.color(0.36, 0.74 * light)));
            }
            let [x, y] = point(1.);
            out.push(e.dot(x, y, 1.45, self.color(0.85, s.peak.sqrt())));
        }
    }
}
