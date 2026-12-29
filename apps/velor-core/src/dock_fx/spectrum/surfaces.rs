//! Broad light under the header text, with softer reflections at the two
//! edges of the dock. Geometry is in DIPs so it also works on a side dock.
use super::{Cmd, Edge, Profile, VelorAppState};
use std::f32::consts::TAU;

struct Light<'a> {
    e: &'a Edge,
    p: &'a Profile,
    phase: f32,
    energy: [f32; 4],
    peak: f32,
}

impl Profile {
    pub(super) fn paint_surface(&self, mut e: Edge, g: &VelorAppState, out: &mut Vec<Cmd>) {
        let mode = g.config.sound_surface.as_str();
        if mode == "classic" {
            self.render(&e, &g.audio_bands, g.audio_peak, out);
            return;
        }
        if e.header {
            // The legacy graphs occupy the gap between text blocks. Here
            // the entire glass is lit. Header commands precede all text.
            e.span = 2. * e.center[0] / e.scale;
        } else {
            e.span += e.half_depth;
        }
        if super::resonance::supported(mode) {
            super::resonance::Scene::new(&e, self, g).paint(mode, out, |x| g.sound.wave(x));
            return;
        }
        let light = Light {
            e: &e,
            p: self,
            phase: if self.reduced { 0. } else { g.sound.phase },
            energy: g.sound.energy,
            peak: g.audio_peak,
        };
        light.paint(mode, out, |u| g.sound.wave(u));
    }
}

impl Light<'_> {
    fn paint(&self, mode: &str, out: &mut Vec<Cmd>, wave: impl Fn(f32) -> f32) {
        if mode == "off"
            || self.e.span < 12.
            || self.e.half_depth < 3.
            || !self.peak.is_finite()
            || self.peak <= 0.015
            || self.p.strength <= 0.
            || self.p.alpha <= 0.
        {
            return;
        }
        out.reserve(48);
        let locations = (self.e.span / 148.).ceil().clamp(3., 12.) as usize;
        let cell = self.e.span / locations as f32;
        for i in 0..locations {
            let u = (i as f32 + 0.5) / locations as f32;
            let x = (u - 0.5) * self.e.span;
            let local = if self.p.reduced { 0. } else { wave(u) };
            let phase = self.phase * 0.87 + TAU * u * 1.17;
            let [lo, mid, hi, onset] = self.energy;
            let voices = [lo, mid, hi];
            let voice = voices[i % 3];
            let power =
                (voice * 0.67 + 0.19 * self.peak + 0.14 * voices[(i + 1) % 3] + 0.24 * local)
                    .min(1.);
            let tint = [[0.24, 0.52, 1.], [0.10, 0.97, 0.77], [0.84, 0.40, 1.]][i % 3];
            let mut color =
                std::array::from_fn::<_, 3, _>(|k| 0.29 * self.p.accent[k] + 0.71 * tint[k]);
            if i % 4 == 3 {
                color = [0.98, 0.53, 0.37];
            }
            let strength = (self.p.strength * power).clamp(0., 1.5)
                * self.p.alpha
                * if self.p.reduced { 0.45 } else { 1. }
                * if self.e.header { 1. } else { 0.63 };
            let pulse = if self.p.reduced {
                0.
            } else {
                local * 0.65 + onset * 0.35
            };
            let spot = Spot {
                x,
                cell,
                phase,
                level: strength,
                pulse,
                color,
            };
            match mode {
                "facets" => self.facets(spot, out),
                "water" => self.water(spot, out),
                _ => self.aurora(spot, out),
            }
        }
    }
    fn glow(&self, out: &mut Vec<Cmd>, x: f32, y: f32, r: f32, color: [f32; 4]) {
        let [cx, cy] = self.e.point(x, y);
        out.push(Cmd::RadialGlow {
            cx,
            cy,
            r: r * self.e.scale,
            color,
        });
    }
    fn aurora(&self, s: Spot, out: &mut Vec<Cmd>) {
        let depth = self.e.half_depth * 2.;
        let drift = (s.phase * 0.77).sin() * s.cell * 0.33;
        let x = s.x + drift;
        let y = depth * (0.5 + 0.54 * (s.phase * 1.48).cos());
        let reach = s.cell * (0.97 + 0.12 * (s.phase * 1.1).sin() + 0.17 * s.pulse);
        self.glow(
            out,
            x,
            y,
            reach,
            s.tint(0., if self.e.header { 0.38 } else { 0.23 }),
        );
        // A denser core sweeps across the broad reflected colour, tracing
        // the glass bevel. Specular points converge as a beat travels past.
        let q = x + s.cell * 0.32 * (s.phase * 1.41).sin();
        let lip = depth * (0.5 + 0.5 * (s.phase * 0.51).cos());
        self.glow(
            out,
            q,
            lip,
            (s.cell * 0.34).min(depth * 1.9),
            s.tint(0.43, 0.26 + 0.24 * s.pulse),
        );
        let t = (s.phase * 1.7).cos();
        let tip = q + t * s.cell * 0.19;
        self.glow(
            out,
            tip,
            lip,
            5. + 9. * s.pulse,
            s.tint(0.84, (0.18 + 0.24 * s.pulse) * (1. - t * t)),
        );
    }
    fn facets(&self, s: Spot, out: &mut Vec<Cmd>) {
        let depth = self.e.half_depth * 2.;
        let x = s.x + s.cell * 0.36 * (s.phase * 1.05).sin();
        let fold = s.cell * 0.30 * (s.phase * 0.9).cos();
        let a = x - fold;
        let b = x + fold;
        let width = s.cell * (0.16 + 0.08 * s.pulse);
        self.glow(out, a, depth, s.cell * 0.83, s.tint(0., 0.28));
        // A luminous bevel with a coloured shadow; offset the highlight
        // relative to its reflection so it appears to turn within the slab.
        let over = depth * 0.4;
        let slope = fold * 0.8;
        let chord = |dx: f32, w: f32, color| {
            self.e.stroke(
                [a - slope + dx, -over],
                [b + slope + dx, depth + over],
                w,
                color,
            )
        };
        out.push(chord(-width * 0.5, width, s.tint(0., 0.10)));
        out.push(chord(-width * 0.14, width * 0.28, s.tint(0.28, 0.14)));
        out.push(chord(0., 1.2, s.tint(0.75, 0.24)));
        let sheen = 0.5 + 0.5 * (s.phase * 2.).sin();
        self.glow(
            out,
            b,
            depth,
            11. + s.cell * 0.12,
            s.tint(0.8, 0.16 + sheen * 0.42),
        );
    }
    fn water(&self, s: Spot, out: &mut Vec<Cmd>) {
        let d = self.e.half_depth;
        let x = s.x + s.cell * 0.15 * (s.phase * 0.61).cos();
        let y = d * (1. + 0.92 * (s.phase * 0.7).sin());
        let [cx, cy] = self.e.point(x, y);
        self.glow(out, x, y, s.cell * 0.82, s.tint(0., 0.28));
        for offset in [0., 0.5] {
            let t = (s.phase * 0.375 + offset).rem_euclid(1.);
            let intensity = (4. * t * (1. - t)).powi(2);
            let radius =
                (3. + s.cell * (0.50 + 0.08 * s.pulse) * (1. - (1. - t).powi(2))) * self.e.scale;
            for (scale, width, alpha) in [(1., 1.1, 0.33), (0.90, 3.5, 0.09)] {
                out.push(Cmd::StrokeCircle {
                    cx,
                    cy,
                    r: radius * scale,
                    width: width * self.e.scale,
                    color: s.tint(0.57, alpha * intensity),
                });
            }
        }
        self.glow(
            out,
            x,
            y,
            5. + s.pulse * d * 0.65,
            s.tint(0.94, 0.20 + 0.45 * s.pulse),
        );
    }
}

struct Spot {
    x: f32,
    cell: f32,
    phase: f32,
    level: f32,
    pulse: f32,
    color: [f32; 3],
}
impl Spot {
    fn tint(&self, white: f32, alpha: f32) -> [f32; 4] {
        let [r, g, b] = self.color.map(|v| v + (1. - v) * white);
        [r, g, b, (self.level * alpha).clamp(0., 0.58)]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock_fx::spectrum::{DockPosition, SpectrumStyle};
    fn render(mode: &str, time: f32, reduced: bool, peak: f32, position: DockPosition) -> Vec<Cmd> {
        let p = Profile {
            accent: [0.16, 0.6, 1.],
            alpha: 1.,
            strength: 1.,
            style: SpectrumStyle::Silk,
            reduced,
        };
        let e = Edge {
            center: [0., 0.],
            position,
            scale: 1.25,
            span: 1920.,
            half_depth: 14.,
            header: true,
        };
        let mut out = Vec::new();
        let light = Light {
            p: &p,
            e: &e,
            energy: [peak, 0.8 * peak, 0.5 * peak, 0.6 * peak],
            phase: if reduced { 0. } else { time },
            peak,
        };
        light.paint(mode, &mut out, |u| (u + time).sin().abs());
        out
    }
    fn geometry(cmds: &[Cmd]) -> Vec<[f32; 5]> {
        cmds.iter()
            .map(|cmd| match *cmd {
                Cmd::RadialGlow { cx, cy, r, .. } => [cx, cy, r, 0., 0.],
                Cmd::StrokeCircle {
                    cx, cy, r, width, ..
                } => [cx, cy, r, width, 0.],
                Cmd::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    width,
                    ..
                } => [x1, y1, x2, y2, width],
                _ => panic!("unexpected surface geometry"),
            })
            .collect()
    }
    #[test]
    fn three_surfaces_animate_across_the_header_and_fall_silent() {
        use DockPosition::Bottom;
        assert!(render("off", 1., false, 0.7, Bottom).is_empty());
        for mode in ["aurora", "facets", "water"] {
            assert!(render(mode, 2., false, 0., Bottom).is_empty());
            let a = geometry(&render(mode, 1., false, 0.63, Bottom));
            let b = geometry(&render(mode, 1.4, false, 0.63, Bottom));
            assert_ne!(a, b);
            assert!(a.len() <= 72);
            assert!(a.iter().any(|v| v[0] < -890.) && a.iter().any(|v| v[0] > 890.));
        }
    }
    #[test]
    fn reduced_motion_keeps_every_reflection_stationary() {
        for mode in ["aurora", "facets", "water"] {
            for side in [
                DockPosition::Top,
                DockPosition::Bottom,
                DockPosition::Left,
                DockPosition::Right,
            ] {
                let a = geometry(&render(mode, 1., true, 0.31, side));
                let b = geometry(&render(mode, 3., true, 0.85, side));
                assert_eq!(a, b);
                assert!(a.iter().flatten().all(|v| v.is_finite()));
            }
        }
    }
}
