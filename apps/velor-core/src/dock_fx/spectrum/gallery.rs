use super::*;
use std::io::Write;
#[test]
fn optical_contact_sheet() {
    let Some(dir) = std::env::var_os("VELOR_GALLERY_DIR") else {
        return;
    };
    let mut f = std::io::BufWriter::new(
        std::fs::File::create(std::path::PathBuf::from(dir).join("optics.csv")).unwrap(),
    );
    for frame in 0..80 {
        let t = std::f32::consts::TAU * frame as f32 / 80.;
        let bands = std::array::from_fn(|i| {
            let x = i as f32 / 15.;
            let beat = (0.5 + 0.5 * (t * 6.).cos()).powi(6);
            let bass = beat * (-45. * (x - 0.13).powi(2)).exp();
            let lead =
                (0.38 + 0.37 * (t * 3.).sin()) * (-80. * (x - 0.5 - 0.34 * t.sin()).powi(2)).exp();
            let air = (0.38 + 0.38 * (t * 9. + 1.).cos()) * (-80. * (x - 0.85).powi(2)).exp();
            (bass + lead + air + 0.07 + 0.05 * (x * 32. + 7. * t).sin()).min(1.)
        });
        let peak = bands.into_iter().fold(0., f32::max);
        for (k, style) in [
            SpectrumStyle::Silk,
            SpectrumStyle::Orbit,
            SpectrumStyle::Tide,
            SpectrumStyle::Halo,
            SpectrumStyle::Prism,
            SpectrumStyle::Wings,
            SpectrumStyle::Crystal,
            SpectrumStyle::Pearls,
        ]
        .into_iter()
        .enumerate()
        {
            for h in [0, 1] {
                let header = h == 0;
                let e = Edge {
                    center: [222., if header { 13. } else { 75. }],
                    position: DockPosition::Bottom,
                    scale: 1.,
                    span: if header { 410. } else { 342. },
                    half_depth: if header { 13. } else { 34. },
                    header,
                };
                let p = Profile {
                    accent: [0.35, 0.75, 1.],
                    style,
                    alpha: if header { 0.93 } else { 1. },
                    strength: 1.,
                    reduced: false,
                };
                let mut cmds = Vec::new();
                p.render(&e, &bands, peak, &mut cmds);
                for cmd in cmds {
                    let (kind, a, b, d, e, w, c) = match cmd {
                        Cmd::Line {
                            x1,
                            y1,
                            x2,
                            y2,
                            width,
                            color,
                        } => ("L", x1, y1, x2, y2, width, color),
                        Cmd::RadialGlow { cx, cy, r, color } => ("G", cx, cy, 0., 0., r, color),
                        Cmd::Circle { cx, cy, r, fill } => ("C", cx, cy, 0., 0., r, fill),
                        _ => unreachable!(),
                    };
                    let [r, g, bl, opacity] = c;
                    writeln!(f,"{frame},{k},{h},{kind},{a:.3},{b:.3},{d:.3},{e:.3},{w:.3},{r:.3},{g:.3},{bl:.3},{opacity:.3}").unwrap();
                }
            }
        }
    }
}

#[test]
fn header_clears_labels_and_contains_all_highlights() {
    for style in [
        SpectrumStyle::Silk,
        SpectrumStyle::Orbit,
        SpectrumStyle::Tide,
        SpectrumStyle::Halo,
        SpectrumStyle::Prism,
        SpectrumStyle::Wings,
        SpectrumStyle::Crystal,
        SpectrumStyle::Pearls,
    ] {
        let p = Profile {
            accent: [0.35, 0.75, 1.],
            style,
            alpha: 0.93,
            strength: 1.5,
            reduced: false,
        };
        let e = Edge {
            center: [500., 13.],
            position: DockPosition::Bottom,
            scale: 1.,
            span: 790.,
            half_depth: 13.,
            header: true,
        };
        for bands in [
            [1.; 16],
            std::array::from_fn(|i| f32::from(i == 2)),
            std::array::from_fn(|i| f32::from(i == 15)),
        ] {
            let mut cmds = Vec::new();
            p.render(&e, &bands, 1., &mut cmds);
            assert!(cmds.len() <= 120);
            let inside = |x: f32, y: f32, r: f32| {
                assert!((x - 500.).abs() + r <= 395. && (y - 13.).abs() + r <= 13.);
            };
            for cmd in cmds {
                match cmd {
                    Cmd::Line {
                        x1,
                        y1,
                        x2,
                        y2,
                        width,
                        ..
                    } => {
                        inside(x1, y1, width / 2.);
                        inside(x2, y2, width / 2.);
                    }
                    Cmd::Circle { cx, cy, r, .. } => inside(cx, cy, r),
                    Cmd::RadialGlow { color, .. } => assert!(color[3] <= 0.21),
                    _ => unreachable!(),
                }
            }
        }
    }
}
