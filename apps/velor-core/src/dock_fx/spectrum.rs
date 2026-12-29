//! Sound travels along the glass, in local DIPs on all four dock edges.
//! Bright highlights stay below the running marks. Faint light pools project
//! into the glass and are clipped by the enclosing dock or bar surface.
#[cfg(test)]
mod gallery;
mod header_light;
mod resonance;
mod styles;
mod surfaces;
mod transparent;
use super::{DockPosition, LayoutFrame, ThemeConfig, VelorAppState, main_dock_island};
use config::schema::{AnimationPreset, GlowColorMode, SpectrumStyle};
use render_engine::OverlayDrawCmd as Cmd;

#[derive(Clone, Copy)]
struct Edge {
    center: [f32; 2],
    position: DockPosition,
    scale: f32,
    span: f32,
    half_depth: f32,
    header: bool,
}

impl Edge {
    fn point(&self, along: f32, inset: f32) -> [f32; 2] {
        let across = self.half_depth - inset;
        let [x, y] = match self.position {
            DockPosition::Bottom => [along, across],
            DockPosition::Top => [along, -across],
            DockPosition::Left => [-across, along],
            DockPosition::Right => [across, along],
        };
        [
            self.center[0] + x * self.scale,
            self.center[1] + y * self.scale,
        ]
    }

    fn stroke(&self, a: [f32; 2], b: [f32; 2], width: f32, color: [f32; 4]) -> Cmd {
        let [x1, y1] = self.point(a[0], a[1]);
        let [x2, y2] = self.point(b[0], b[1]);
        Cmd::Line {
            x1,
            y1,
            x2,
            y2,
            width: width * self.scale,
            color,
        }
    }
}

pub(super) fn draw(
    frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    alpha: f32,
    slide: [f32; 2],
    guard: &VelorAppState,
    cmds: &mut Vec<Cmd>,
) -> bool {
    let island = main_dock_island(frame, guard.config.layout);
    let sb = frame.surface_bounds;
    let position = guard.config.position;
    let (width, depth) = match position {
        DockPosition::Bottom | DockPosition::Top => (island.width, island.height),
        DockPosition::Left | DockPosition::Right => (island.height, island.width),
    };
    let spring = guard.island_width_spring.value;
    let width = if spring > 1. { spring } else { width };
    let pad = theme.corner_radius.min(depth * 0.5).max(12.) + 5.;
    let edge = Edge {
        center: [
            (island.x + 0.5 * island.width - sb.x) * scale + slide[0],
            (island.y + 0.5 * island.height - sb.y) * scale + slide[1],
        ],
        position,
        scale,
        span: (width - 2. * pad).max(0.),
        half_depth: 0.5 * depth,
        header: false,
    };
    let profile = Profile::new(guard, theme, alpha);
    profile.paint_surface(edge, guard, cmds);
    if guard.config.sound_spill
        && resonance::supported(&guard.config.sound_surface)
        && !profile.reduced
    {
        // The caller has opened a rounded clip. Close it exactly once, then
        // draw a narrow halo in the existing margin of the dock host.
        cmds.push(Cmd::PopClip);
        let mut full = edge;
        full.span = width;
        resonance::Scene::new(&full, &profile, guard).spill(&guard.config.sound_surface, cmds);
        return true;
    }
    false
}

struct Profile {
    accent: [f32; 3],
    alpha: f32,
    strength: f32,
    style: SpectrumStyle,
    reduced: bool,
}

struct Signal {
    bands: [f32; 16],
    peak: f32,
    bass: f32,
    mid: f32,
    air: f32,
    centroid: f32,
    reduced: bool,
}

impl Signal {
    fn new(raw: &[f32; 16], peak: f32, strength: f32, reduced: bool) -> Self {
        let amplify = |v: f32| {
            if v.is_finite() {
                (v * strength).clamp(0., 1.)
            } else {
                0.
            }
        };
        let bands = raw.map(amplify);
        let peak = amplify(peak);
        let max = |s: &[f32]| s.iter().copied().fold(0., f32::max);
        let weight = bands.iter().map(|v| v * v).sum::<f32>();
        let moment = bands
            .iter()
            .enumerate()
            .map(|(i, v)| (i as f32 - 7.5) * v * v)
            .sum::<f32>();
        Self {
            peak,
            bass: max(&bands[..5]),
            mid: max(&bands[5..11]),
            air: max(&bands[11..]),
            centroid: (moment / (7.5 * weight.max(0.0001))).clamp(-1., 1.),
            bands,
            reduced,
        }
    }
    // Fixed geometry in reduced motion. Brightness still follows the music.
    fn motion(&self, v: f32) -> f32 {
        if self.reduced { 0.5 } else { v }
    }
    fn sample(&self, t: f32) -> f32 {
        let p = t.clamp(0., 1.) * 15.;
        let i = p as usize;
        let f = p - i as f32;
        let blend = f * f * (3. - 2. * f);
        self.bands[i] + (self.bands[(i + 1).min(15)] - self.bands[i]) * blend
    }
}

impl Profile {
    fn new(g: &VelorAppState, theme: &ThemeConfig, alpha: f32) -> Self {
        let [r, gc, b, _] = theme.accent_color;
        let accent = if g.config.glow_color_mode == GlowColorMode::Custom {
            g.config.glow_custom_color
        } else {
            [r, gc, b]
        };
        Self {
            accent: accent.map(|v| v.clamp(0., 1.)),
            alpha,
            style: g.config.spectrum_style,
            strength: g.config.spectrum_strength.clamp(0., 1.5),
            reduced: g.config.animation_preset == AnimationPreset::ReduceMotion,
        }
    }
    fn color(&self, whiten: f32, light: f32) -> [f32; 4] {
        let [r, g, b] = self.accent.map(|c| c + (1. - c) * whiten);
        [r, g, b, (self.alpha * light).clamp(0., 1.)]
    }

    fn render(&self, edge: &Edge, bands: &[f32; 16], peak: f32, cmds: &mut Vec<Cmd>) {
        if edge.span < 12.
            || edge.half_depth < 3.
            || self.alpha <= 0.
            || self.strength <= 0.
            || !peak.is_finite()
            || peak <= 0.015
        {
            return;
        }
        let s = Signal::new(bands, peak, self.strength, self.reduced);
        if s.bands.iter().all(|&v| v < 0.001) || edge.span < 60. {
            // When only a device peak is available, use one lens, no invented bands.
            let length = edge.span * (0.08 + 0.4 * s.motion(s.peak));
            cmds.push(edge.stroke(
                [-length, 3.],
                [length, 3.],
                4.,
                self.color(0., 0.38 * s.peak),
            ));
            cmds.push(edge.stroke(
                [-length, 3.],
                [length, 3.],
                1.8,
                self.color(0.45, s.peak.sqrt()),
            ));
            return;
        }
        cmds.reserve(96);
        self.illumination(edge, &s, cmds);
        if edge.header && edge.half_depth >= 9. {
            self.header_light(edge, &s, cmds);
            return;
        }
        match self.style {
            SpectrumStyle::Tide | SpectrumStyle::Silk => self.waves(edge, &s, cmds),
            SpectrumStyle::Orbit | SpectrumStyle::Pearls => self.drops(edge, &s, cmds),
            SpectrumStyle::Crystal | SpectrumStyle::Prism => self.facets(edge, &s, cmds),
            SpectrumStyle::Halo | SpectrumStyle::Wings => self.flares(edge, &s, cmds),
        }
    }
}

pub(crate) fn header(
    guard: &VelorAppState,
    theme: &ThemeConfig,
    scale: f32,
    size: [f32; 2],
    zones: &[(crate::top_bar::TopZone, f32, f32)],
    cmds: &mut Vec<Cmd>,
) {
    if !guard.config.audio_header || guard.audio_peak <= 0.015 {
        return;
    }
    let [w, h] = size;
    if guard.config.top_bar_transparent {
        transparent::draw(guard, theme, scale, [w, h], zones, cmds);
        return;
    }
    let width = w / scale;
    let span = (width - 910.).clamp(width * 0.18, width * 0.56).min(1080.);
    let edge = Edge {
        center: [w * 0.5, h * 0.5],
        position: DockPosition::Bottom,
        scale,
        span,
        half_depth: h * 0.5 / scale,
        header: true,
    };
    let profile = Profile::new(guard, theme, 0.93);
    // The header already contains system labels. Put its reflected light
    // behind them, including on compact screens or with the HUD visible.
    let start = cmds.len();
    profile.paint_surface(edge, guard, cmds);
    cmds.rotate_left(start);
}

#[cfg(test)]
mod tests {
    use super::*;
    const STYLES: [SpectrumStyle; 8] = [
        SpectrumStyle::Silk,
        SpectrumStyle::Tide,
        SpectrumStyle::Prism,
        SpectrumStyle::Orbit,
        SpectrumStyle::Crystal,
        SpectrumStyle::Halo,
        SpectrumStyle::Pearls,
        SpectrumStyle::Wings,
    ];
    fn profile(style: SpectrumStyle) -> Profile {
        Profile {
            style,
            accent: [0.2, 0.5, 0.9],
            alpha: 1.,
            strength: 1.,
            reduced: false,
        }
    }
    fn edge(position: DockPosition) -> Edge {
        Edge {
            center: [0.; 2],
            position,
            scale: 1.5,
            span: 340.,
            half_depth: 36.,
            header: false,
        }
    }
    #[test]
    fn quiet_and_peak_only_outputs_do_not_show_a_false_spectrum() {
        let mut out = Vec::new();
        let e = edge(DockPosition::Bottom);
        for style in STYLES {
            let mut p = profile(style);
            p.render(&e, &[0.; 16], 0., &mut out);
            assert!(out.is_empty());
            p.render(&e, &[0.; 16], 0.45, &mut out);
            assert_eq!(out.len(), 2);
            out.clear();
            p.strength = 0.;
            p.render(&e, &[0.9; 16], 0.9, &mut out);
            assert!(out.is_empty());
        }
    }
    #[test]
    fn all_four_edges_clear_the_running_app_marks_at_maximum_strength() {
        for pos in [
            DockPosition::Bottom,
            DockPosition::Top,
            DockPosition::Left,
            DockPosition::Right,
        ] {
            let e = edge(pos);
            for style in STYLES {
                let mut p = profile(style);
                p.strength = 1.5;
                for bands in [
                    [1.; 16],
                    std::array::from_fn(|i| f32::from(i == 15)),
                    std::array::from_fn(|i| f32::from(i == 0)),
                ] {
                    let mut out = Vec::new();
                    p.render(&e, &bands, 1., &mut out);
                    assert!(!out.is_empty() && out.len() <= 120);
                    let check = |x: f32, y: f32, r: f32| {
                        let inset = e.half_depth
                            - match pos {
                                DockPosition::Bottom => y,
                                DockPosition::Top => -y,
                                DockPosition::Left => -x,
                                DockPosition::Right => x,
                            } / e.scale;
                        let side = inset.min(2. * e.half_depth - inset);
                        assert!(side - r / e.scale >= -0.01, "{style:?}: {side} r={r}");
                        assert!(side + r / e.scale < 6., "{style:?}: {side} r={r}");
                    };
                    for cmd in out {
                        match cmd {
                            Cmd::Circle { cx, cy, r, .. } => check(cx, cy, r),
                            Cmd::Line {
                                x1,
                                y1,
                                x2,
                                y2,
                                width,
                                ..
                            } => {
                                check(x1, y1, width * 0.5);
                                check(x2, y2, width * 0.5);
                            }
                            Cmd::RadialGlow { color, .. } => assert!(color[3] <= 0.32),
                            _ => unreachable!(),
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn reduced_motion_changes_brightness_without_moving_the_marks() {
        for style in STYLES {
            let mut p = profile(style);
            p.reduced = true;
            let sample = |volume: f32| {
                let mut out = Vec::new();
                p.render(&edge(DockPosition::Bottom), &[volume; 16], volume, &mut out);
                let mut brightness = 0.;
                let geometry = out
                    .iter()
                    .map(|cmd| match *cmd {
                        Cmd::Line {
                            x1,
                            y1,
                            x2,
                            y2,
                            width,
                            color,
                        } => {
                            brightness += color[3];
                            [x1, y1, x2, y2, width]
                        }
                        Cmd::Circle { cx, cy, r, fill }
                        | Cmd::RadialGlow {
                            cx,
                            cy,
                            r,
                            color: fill,
                        } => {
                            brightness += fill[3];
                            [cx, cy, r, 0., 0.]
                        }
                        _ => unreachable!(),
                    })
                    .collect::<Vec<_>>();
                (geometry, brightness)
            };
            let (a, lo) = sample(0.12);
            let (b, hi) = sample(0.86);
            assert_eq!(a, b, "{style:?}");
            assert!(lo < hi);
        }
    }
    #[test]
    fn equal_peak_bass_and_treble_have_distinct_spatial_responses() {
        for style in STYLES {
            let p = profile(style);
            let sample = |idx: usize| {
                let mut out = Vec::new();
                let mut signal = [0.; 16];
                signal[idx] = 0.63;
                p.render(&edge(DockPosition::Bottom), &signal, 0.63, &mut out);
                out.iter()
                    .filter_map(|cmd| match *cmd {
                        Cmd::Line { x1, y1, x2, y2, .. } => Some([x1, y1, x2, y2]),
                        Cmd::Circle { cx, cy, r, .. } => Some([cx, cy, r, 0.]),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            assert_ne!(sample(1), sample(14), "{style:?}");
        }
    }
}
