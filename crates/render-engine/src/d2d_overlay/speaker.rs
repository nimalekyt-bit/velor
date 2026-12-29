use super::D2DOverlayRenderer;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::{ID2D1Factory1, ID2D1PathGeometry};
pub(super) struct Geometry {
    body: ID2D1PathGeometry,
    waves: [ID2D1PathGeometry; 3],
}
fn p(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}
fn curve(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> D2D1_BEZIER_SEGMENT {
    D2D1_BEZIER_SEGMENT {
        point1: p(a[0], a[1]),
        point2: p(b[0], b[1]),
        point3: p(c[0], c[1]),
    }
}
impl Geometry {
    pub fn create(factory: &ID2D1Factory1) -> windows::core::Result<Self> {
        // SAFETY: each owned path is closed and retained by this renderer.
        unsafe {
            let body = factory.CreatePathGeometry()?;
            let sink = body.Open()?;
            sink.BeginFigure(p(-6.7, -2.2), D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(p(-4.7, -2.2));
            sink.AddLine(p(-1.6, -4.9));
            sink.AddBezier(&curve([-1.0, -5.4], [-0.3, -5.0], [-0.3, -4.2]));
            sink.AddLine(p(-0.3, 4.2));
            sink.AddBezier(&curve([-0.3, 5.0], [-1.0, 5.4], [-1.6, 4.9]));
            sink.AddLine(p(-4.7, 2.2));
            sink.AddLine(p(-6.7, 2.2));
            sink.AddBezier(&curve([-7.3, 2.2], [-7.5, 1.9], [-7.5, 1.3]));
            sink.AddLine(p(-7.5, -1.3));
            sink.AddBezier(&curve([-7.5, -1.9], [-7.3, -2.2], [-6.7, -2.2]));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            let mut paths = Vec::new();
            for radius in [3., 5.2, 7.4] {
                let path = factory.CreatePathGeometry()?;
                let sink = path.Open()?;
                let k = radius * std::f32::consts::FRAC_1_SQRT_2;
                sink.BeginFigure(p(0.6 + k, -k), D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddBezier(&curve(
                    [0.6 + radius * 1.10, -radius * 0.32],
                    [0.6 + radius * 1.10, radius * 0.32],
                    [0.6 + k, k],
                ));
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.Close()?;
                paths.push(path.into());
            }
            Ok(Self {
                body: body.into(),
                waves: paths.try_into().ok().unwrap(),
            })
        }
    }
}
fn levels(volume: f32, muted: bool) -> usize {
    if muted || !volume.is_finite() || volume < 0.02 {
        0
    } else if volume > 0.65 {
        3
    } else if volume > 0.25 {
        2
    } else {
        1
    }
}
pub(super) fn draw(
    renderer: &D2DOverlayRenderer,
    (cx, cy, scale): (f32, f32, f32),
    volume: f32,
    muted: bool,
    color: [f32; 4],
) {
    if scale <= 0. || !scale.is_finite() || color[3] <= 0.005 {
        return;
    }
    // SAFETY: all geometries and the brush belong to this renderer. Transform is restored.
    unsafe {
        let mut saved = Matrix3x2::identity();
        renderer.ctx.GetTransform(&mut saved);
        renderer.ctx.SetTransform(&Matrix3x2 {
            M11: scale,
            M12: 0.,
            M21: 0.,
            M22: scale,
            M31: cx,
            M32: cy,
        });
        let brush = renderer.set_brush(color);
        let shape = &renderer.speaker;
        renderer.ctx.FillGeometry(&shape.body, brush, None);
        let count = levels(volume, muted);
        for wave in shape.waves.iter().take(count) {
            renderer
                .ctx
                .DrawGeometry(wave, brush, 1.35, renderer.round_stroke.as_ref());
        }
        if count == 0 {
            for dy in [-2.5, 2.5] {
                renderer.ctx.DrawLine(
                    p(2.3, dy),
                    p(7., -dy),
                    brush,
                    1.4,
                    renderer.round_stroke.as_ref(),
                );
            }
        }
        renderer.ctx.SetTransform(&saved);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volume_waves_and_mute_have_three_stable_levels() {
        assert_eq!([0., 0.1, 0.5, 1.].map(|v| levels(v, false)), [0, 1, 2, 3]);
        assert_eq!(levels(f32::NAN, false), 0);
        assert_eq!(levels(1., true), 0);
    }
}
