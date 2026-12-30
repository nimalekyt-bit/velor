use super::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::{
    D2D1_QUADRATIC_BEZIER_SEGMENT, ID2D1GeometrySink, ID2D1PathGeometry,
};
pub(super) struct Glyphs {
    play: ID2D1PathGeometry,
    arrows: ID2D1PathGeometry,
    shield: ID2D1PathGeometry,
    gear: ID2D1PathGeometry,
    sun: ID2D1PathGeometry,
}
fn p(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}
fn bez(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> D2D1_BEZIER_SEGMENT {
    D2D1_BEZIER_SEGMENT {
        point1: p(a[0], a[1]),
        point2: p(b[0], b[1]),
        point3: p(c[0], c[1]),
    }
}
fn path(
    factory: &ID2D1Factory1,
    build: impl FnOnce(&ID2D1GeometrySink),
) -> windows::core::Result<ID2D1PathGeometry> {
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        build(&sink);
        sink.Close()?;
        Ok(path.into())
    }
}
fn circle(s: &ID2D1GeometrySink, r: f32) {
    let k = r * 0.5522848;
    unsafe {
        s.BeginFigure(p(r, 0.), D2D1_FIGURE_BEGIN_HOLLOW);
        for (a, b, c) in [
            ([r, k], [k, r], [0., r]),
            ([-k, r], [-r, k], [-r, 0.]),
            ([-r, -k], [-k, -r], [0., -r]),
            ([k, -r], [r, -k], [r, 0.]),
        ] {
            s.AddBezier(&bez(a, b, c));
        }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
    }
}
impl Glyphs {
    pub fn create(factory: &ID2D1Factory1) -> windows::core::Result<Self> {
        Ok(Self {
            play: path(factory, play)?,
            arrows: path(factory, arrows)?,
            shield: path(factory, shield)?,
            gear: path(factory, gear)?,
            sun: path(factory, sun)?,
        })
    }
}
fn play(s: &ID2D1GeometrySink) {
    // Optically centered filled rounded triangle matching SF Symbols play.fill.
    unsafe {
        s.BeginFigure(p(-3.8, -5.8), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&bez([-3.8, -6.5], [-3.2, -6.8], [-2.5, -6.4]));
        s.AddLine(p(5.2, -1.0));
        s.AddBezier(&bez([5.9, -0.4], [5.9, 0.4], [5.2, 1.0]));
        s.AddLine(p(-2.5, 6.4));
        s.AddBezier(&bez([-3.2, 6.8], [-3.8, 6.5], [-3.8, 5.8]));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
    }
}
fn arrows(s: &ID2D1GeometrySink) {
    unsafe {
        for x in [-3.2, 2.9] {
            s.BeginFigure(p(x - 2.5, -4.4), D2D1_FIGURE_BEGIN_FILLED);
            s.AddBezier(&bez([x - 2.5, -4.9], [x - 2.1, -5.0], [x - 1.6, -4.6]));
            s.AddLine(p(x + 3.4, -0.7));
            s.AddBezier(&bez([x + 4.0, -0.2], [x + 4.0, 0.2], [x + 3.4, 0.7]));
            s.AddLine(p(x - 1.6, 4.6));
            s.AddBezier(&bez([x - 2.1, 5.0], [x - 2.5, 4.9], [x - 2.5, 4.4]));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
    }
}
fn shield(s: &ID2D1GeometrySink) {
    unsafe {
        s.BeginFigure(p(0., -6.3), D2D1_FIGURE_BEGIN_HOLLOW);
        s.AddBezier(&bez([1.7, -5.2], [3.2, -4.6], [5.2, -4.2]));
        s.AddBezier(&bez([5.3, 1.1], [3.8, 4.3], [0., 6.4]));
        s.AddBezier(&bez([-3.8, 4.3], [-5.3, 1.1], [-5.2, -4.2]));
        s.AddBezier(&bez([-3.2, -4.6], [-1.7, -5.2], [0., -6.3]));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.BeginFigure(p(-2.4, 0.), D2D1_FIGURE_BEGIN_HOLLOW);
        s.AddLine(p(-0.5, 2.0));
        s.AddLine(p(2.8, -1.8));
        s.EndFigure(D2D1_FIGURE_END_OPEN);
    }
}
fn gear(s: &ID2D1GeometrySink) {
    let points: Vec<_> = (0..48)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 48.;
            let r = if matches!(i % 6, 2 | 3) { 6.6 } else { 5.0 };
            p(a.cos() * r, a.sin() * r)
        })
        .collect();
    let mid = |a: D2D_POINT_2F, b: D2D_POINT_2F| p((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    unsafe {
        s.BeginFigure(mid(points[47], points[0]), D2D1_FIGURE_BEGIN_HOLLOW);
        for i in 0..48 {
            s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: points[i],
                point2: mid(points[i], points[(i + 1) % 48]),
            });
        }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
    }
    circle(s, 2.1);
}
fn sun(s: &ID2D1GeometrySink) {
    circle(s, 2.9);
    unsafe {
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            s.BeginFigure(p(a.cos() * 4.5, a.sin() * 4.5), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddLine(p(a.cos() * 6.4, a.sin() * 6.4));
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        }
    }
}
pub(super) fn draw(
    renderer: &D2DOverlayRenderer,
    kind: OverlayGlyph,
    (cx, cy, scale): (f32, f32, f32),
    color: [f32; 4],
) {
    if !scale.is_finite() || scale <= 0. || color[3] <= 0.005 {
        return;
    }
    let glyphs = &renderer.glyphs;
    let geometry = match kind {
        OverlayGlyph::MediaPlay => &glyphs.play,
        OverlayGlyph::MediaPrevious | OverlayGlyph::MediaNext => &glyphs.arrows,
        OverlayGlyph::Shield => &glyphs.shield,
        OverlayGlyph::Gear => &glyphs.gear,
        OverlayGlyph::Sun => &glyphs.sun,
    };
    unsafe {
        let mut saved = Matrix3x2::identity();
        renderer.ctx.GetTransform(&mut saved);
        renderer.ctx.SetTransform(&Matrix3x2 {
            M11: if kind == OverlayGlyph::MediaPrevious {
                -scale
            } else {
                scale
            },
            M12: 0.,
            M21: 0.,
            M22: scale,
            M31: cx,
            M32: cy,
        });
        let brush = renderer.set_brush(color);
        if matches!(
            kind,
            OverlayGlyph::MediaPlay | OverlayGlyph::MediaPrevious | OverlayGlyph::MediaNext
        ) {
            renderer.ctx.FillGeometry(geometry, brush, None);
        } else {
            renderer
                .ctx
                .DrawGeometry(geometry, brush, 1.4, renderer.round_stroke.as_ref());
        }
        renderer.ctx.SetTransform(&saved);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_vectors_have_bounded_outlines_and_filled_transport_arrows() {
        let factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
        let g = Glyphs::create(&factory).unwrap();
        unsafe {
            for path in [&g.arrows, &g.shield, &g.gear, &g.sun] {
                let r = path.GetWidenedBounds(1.4, None, None, 0.1).unwrap();
                assert!(r.left >= -8. && r.right <= 8. && r.top >= -8. && r.bottom <= 8.);
            }
            assert!(
                g.play
                    .FillContainsPoint(p(0., 0.), None, 0.1)
                    .unwrap()
                    .as_bool()
            );
            assert!(
                g.arrows
                    .FillContainsPoint(p(-3., 0.), None, 0.1)
                    .unwrap()
                    .as_bool()
            );
            assert!(
                g.arrows
                    .FillContainsPoint(p(3., 0.), None, 0.1)
                    .unwrap()
                    .as_bool()
            );
            assert_eq!(g.sun.GetFigureCount().unwrap(), 9);
        }
    }
}
