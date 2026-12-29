//! Transparent headers have no backing plate. Paint light only in the open
//! space between menu items and the tray, with a physical guard band on all sides.
use super::{Cmd, DockPosition, Edge, Profile, ThemeConfig, VelorAppState};
use std::f32::consts::TAU;

use crate::top_bar::TopZone;

// Their visual width is not encoded by text commands (the tray can contain
// just a chevron). Keep the same exclusions for all locales and DPI scales.
fn vacant(
    [width, height]: [f32; 2],
    scale: f32,
    zones: &[(TopZone, f32, f32)],
    hud: bool,
) -> Option<Edge> {
    if !scale.is_finite() || scale <= 0. || height < 14. || width < 80. {
        return None;
    }
    let mut left = 0_f32;
    let mut right = width / scale;
    for &(zone, x1, x2) in zones {
        match zone {
            TopZone::System | TopZone::File | TopZone::View | TopZone::Windows => {
                left = left.max(x2)
            }
            TopZone::Tray if hud => right = right.min(x1 - 174.),
            _ => right = right.min(x1),
        }
    }
    let left = (left + 12.) * scale;
    let right = (right - 12.) * scale;
    if right - left < 56. * scale {
        return None;
    }
    Some(Edge {
        center: [(left + right) * 0.5, height * 0.5],
        position: DockPosition::Bottom,
        scale,
        span: ((right - left) / scale).min(840.),
        half_depth: height * 0.5 / scale,
        header: true,
    })
}

pub(super) fn draw(
    g: &VelorAppState,
    theme: &ThemeConfig,
    scale: f32,
    size: [f32; 2],
    zones: &[(TopZone, f32, f32)],
    out: &mut Vec<Cmd>,
) {
    let mode = g.config.sound_surface.as_str();
    if mode == "off" || g.config.spectrum_strength <= 0. {
        return;
    }
    let Some(e) = vacant(size, scale, zones, g.config.perf_hud_enabled) else {
        return;
    };
    let start = out.len();
    let mut p = Profile::new(g, theme, 0.95);
    p.accent = g.sound.palette.map(|x| x.clamp(0., 1.));
    if mode == "classic" {
        let mut narrow = e;
        narrow.span = (e.span - 20.).min(465.);
        p.render(&narrow, &g.audio_bands, g.audio_peak, out);
    } else {
        let light = Light {
            edge: e,
            energy: g.sound.header_energy,
            origin: g.sound.origin,
            time: if p.reduced {
                0.
            } else {
                g.sound.phase * g.config.sound_travel.clamp(0., 2.)
            },
            profile: p,
            density: g.config.sound_particles.clamp(0., 2.),
        };
        light.draw(mode, out, |x| g.sound.wave(x));
    }
    out.rotate_left(start);
}

struct Light {
    edge: Edge,
    profile: Profile,
    energy: [f32; 4],
    origin: f32,
    time: f32,
    density: f32,
}
impl Light {
    // Every highlight has a soft falloff, a coloured body, and a separate
    // specular reflection. All three stay strictly within the transparent HWND.
    fn bead(&self, out: &mut Vec<Cmd>, uv: [f32; 2], radius: f32, hue: f32, level: f32) {
        let e = &self.edge;
        let x = (uv[0].clamp(0., 1.) - 0.5) * (e.span - 2. * e.half_depth);
        let y = e.half_depth * (1. + uv[1].clamp(-0.63, 0.63));
        let r = (e.half_depth * radius)
            .min(e.half_depth - (e.half_depth - y).abs() - 1.5)
            .max(0.25);
        let a = (level * self.profile.strength * if self.profile.reduced { 0.48 } else { 1. })
            .clamp(0., 1.);
        let mut c = self.profile.tint(hue, a);
        c[3] *= 0.68;
        let [cx, cy] = e.point(x, y);
        out.push(Cmd::RadialGlow {
            cx,
            cy,
            r: r * e.scale,
            color: c,
        });
        out.push(e.dot(x, y, (r * 0.23).min(1.85), self.profile.tint(hue, a * 0.82)));
        out.push(e.dot(
            x - 0.08 * r,
            y + 0.08 * r,
            (r * 0.105).min(0.93),
            self.profile.color(0.88, a),
        ));
    }

    fn count(&self, mode: &str) -> usize {
        match mode {
            "echo" => 14,
            "flow" | "facets" => 18,
            "stardust" => (18. * self.density).round() as usize,
            "mercury" | "water" => 9,
            "gravity" => 11,
            "liquid" => 23,
            _ => 26,
        }
    }
    fn draw(&self, mode: &str, q: &mut Vec<Cmd>, wave: impl Fn(f32) -> f32) {
        let t = self.time;
        let n = self.count(mode);
        let mut previous = None::<[f32; 2]>;
        let continuous = matches!(mode, "liquid" | "aurora" | "flow" | "facets" | "echo");
        for i in 0..n {
            let u = (i as f32 + 0.5) / n as f32;
            let a = t + u * TAU;
            let (x, y, size, amp) = self.sample(mode, i, u, wave(u));
            let hue = 0.5 + 0.5 * (2. * a).cos();
            let point = [
                (x.clamp(0., 1.) - 0.5) * (self.edge.span - 2. * self.edge.half_depth),
                self.edge.half_depth * (1. + y.clamp(-0.6, 0.6)),
            ];
            if continuous
                && let Some(last) = previous
                && (last[0] - point[0]).abs() < self.edge.span * 0.13
            {
                let gain =
                    self.profile.strength * (if self.profile.reduced { 0.34 } else { 0.85 }) * amp;
                q.push(self.edge.stroke(
                    last,
                    point,
                    5_f32.min(self.edge.half_depth * 0.5),
                    self.profile.tint(hue, 0.24 * gain),
                ));
                q.push(
                    self.edge
                        .stroke(last, point, 1.25, self.profile.tint(hue, 0.62 * gain)),
                );
            }
            previous = Some(point);
            self.bead(q, [x, y], size, hue, amp);
        }
    }
    fn sample(&self, mode: &str, i: usize, u: f32, spark: f32) -> (f32, f32, f32, f32) {
        let [bass, mid, air, hit] = self.energy;
        let t = self.time;
        let power = bass.max(mid).max(air);
        let motion = if self.profile.reduced { 0. } else { 1. };
        let a = t + u * TAU;
        let v = self.energy[i % 3];
        match mode {
            "echo" => {
                let from = self.origin.clamp(0.08, 0.92);
                let d = (u - from).abs();
                let crest = (0.5 + 0.5 * (t * 5. - d * 13.).cos()).powi(4);
                (
                    u,
                    (u - from) * 0.38,
                    0.85,
                    0.22 * power + 0.8 * spark + 0.48 * crest * mid,
                )
            }
            "flow" | "facets" => {
                let h = (i % 9) as f32 / 9.;
                let dir = if i < 9 { 1. } else { -1. };
                let p = t * 0.82 + dir * 0.32 * h;
                (
                    0.5 + dir * 0.44 * p.sin(),
                    dir * 0.3 * p.cos(),
                    0.2 + 0.68 * (1. - h),
                    (0.7 * mid + 0.3 * air + 0.25 * hit) * (1. - h),
                )
            }
            "gravity" => (
                u,
                0.5 * (a - 2.5 * t).sin() * (0.32 + 0.68 * motion * bass),
                0.75,
                0.27 * mid + bass * 0.52 + spark * 0.51,
            ),
            "stardust" => {
                let seed = (i as f32 * 0.618034).fract();
                let f = 0.5 + 0.5 * (seed * TAU + t * 1.93).sin();
                (
                    u + 0.028 * (a * 1.31).sin(),
                    0.58 * (seed * 32. + t).cos(),
                    0.22 + 0.37 * f,
                    air * f + power * 0.21,
                )
            }
            "mercury" | "water" => {
                let group = (i / 3) as f32;
                let r = (i % 3) as f32;
                let p = group * 2.13 + t * 0.71;
                (
                    0.5 + 0.42 * p.sin() + 0.019 * r * (p * 3.).cos(),
                    0.33 * (p * 2. + r).cos(),
                    0.86 - r * 0.24,
                    0.39 * power + v * 0.48,
                )
            }
            "liquid" => (
                u,
                0.38 * (a * 1.58).sin() + 0.16 * (a * 3. - t).cos(),
                0.85,
                0.48 * mid + 0.18 * bass + 0.35 * spark,
            ),
            _ => {
                let curtain = (a * 1.4).sin();
                (
                    u + 0.027 * (a * 0.87).cos(),
                    0.38 * curtain,
                    0.89,
                    0.18 * power + (0.31 + 0.21 * curtain) * v,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock_fx::spectrum::SpectrumStyle;

    #[test]
    fn protects_icon_only_tray_and_optional_perf_hud() {
        let zones = [
            (TopZone::Windows, 300., 390.),
            (TopZone::Tray, 820., 844.),
            (TopZone::Search, 846., 872.),
        ];
        for scale in [1., 1.25, 1.5, 2.] {
            for hud in [false, true] {
                let e = vacant([1280. * scale, 26. * scale], scale, &zones, hud).unwrap();
                let half = e.span * 0.5 * scale;
                assert!(e.center[0] - half >= 402. * scale - 0.01);
                assert!(
                    e.center[0] + half
                        <= if hud {
                            634. * scale + 0.01
                        } else {
                            808. * scale + 0.01
                        }
                );
            }
        }
        assert!(
            vacant(
                [480., 26.],
                1.,
                &[(TopZone::Windows, 300., 410.), (TopZone::Tray, 453., 480.)],
                false
            )
            .is_none()
        );
    }

    #[test]
    fn transparent_light_fits_and_motion_can_stop() {
        for scale in [0.75, 1., 1.25, 1.5, 2., 3.] {
            for width in [160., 680., 1920., 3840.] {
                let h = (26_f32 * scale).round();
                let Some(edge) = vacant([width, h], scale, &[], false) else {
                    continue;
                };
                for mode in [
                    "echo", "gravity", "stardust", "mercury", "liquid", "flow", "aurora", "facets",
                    "water",
                ] {
                    for i in 0..25 {
                        let l = Light {
                            edge,
                            profile: Profile {
                                style: SpectrumStyle::Silk,
                                accent: [0.24, 0.52, 1.],
                                alpha: 1.,
                                strength: 1.5,
                                reduced: false,
                            },
                            time: i as f32 * 0.63,
                            energy: [1.; 4],
                            origin: 0.7,
                            density: 2.,
                        };
                        let mut out = Vec::new();
                        l.draw(mode, &mut out, |_| 1.);
                        assert!(!out.is_empty() && out.len() <= 130);
                        for item in out {
                            let (x, y, r) = match item {
                                Cmd::Circle { cx, cy, r, .. }
                                | Cmd::RadialGlow { cx, cy, r, .. } => (cx, cy, r),
                                Cmd::Line {
                                    x1,
                                    x2,
                                    y1,
                                    y2,
                                    width: thickness,
                                    ..
                                } => {
                                    for (x, y) in [(x1, y1), (x2, y2)] {
                                        let r = thickness * 0.5;
                                        assert!(
                                            x - r > 0. && x + r < width && y - r > 0. && y + r < h
                                        );
                                    }
                                    continue;
                                }
                                _ => panic!("an unbounded primitive could create a border"),
                            };
                            assert!(x - r > 0. && x + r < width && y - r > 0. && y + r < h);
                        }
                    }
                }
            }
        }
    }
}
