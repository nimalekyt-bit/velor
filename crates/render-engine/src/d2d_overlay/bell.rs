use super::D2DOverlayRenderer;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{ID2D1Factory1, ID2D1PathGeometry};

fn point(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}
fn curve(a: [f32; 2], b: [f32; 2], end: [f32; 2]) -> D2D1_BEZIER_SEGMENT {
    D2D1_BEZIER_SEGMENT {
        point1: point(a[0], a[1]),
        point2: point(b[0], b[1]),
        point3: point(end[0], end[1]),
    }
}
/// One cached outline in DIP. The shoulders widen into a flared, continuous lip.
pub(super) fn create(factory: &ID2D1Factory1) -> windows::core::Result<ID2D1PathGeometry> {
    // SAFETY: the sink and path are owned here and closed before the path is returned.
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(point(-5.8, 3.1), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddBezier(&curve([-4.4, 1.5], [-4.1, 0.2], [-4.1, -1.5]));
        sink.AddBezier(&curve([-4.1, -4.2], [-2.6, -6.0], [0., -6.0]));
        sink.AddBezier(&curve([2.6, -6.0], [4.1, -4.2], [4.1, -1.5]));
        sink.AddBezier(&curve([4.1, 0.2], [4.4, 1.5], [5.8, 3.1]));
        sink.AddBezier(&curve([6.2, 3.6], [5.9, 4.1], [5.2, 4.1]));
        sink.AddLine(point(-5.2, 4.1));
        sink.AddBezier(&curve([-5.9, 4.1], [-6.2, 3.6], [-5.8, 3.1]));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        // The short curved clapper sits immediately below the lip.
        sink.BeginFigure(point(-1.2, 5.8), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddBezier(&curve([-0.8, 6.7], [0.8, 6.7], [1.2, 5.8]));
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
        Ok(path.into())
    }
}
pub(super) fn draw(renderer: &D2DOverlayRenderer, cx: f32, cy: f32, scale: f32, color: [f32; 4]) {
    if color[3] <= 0.005 || !scale.is_finite() || scale <= 0. {
        return;
    }
    // SAFETY: the cached geometry belongs to this renderer. Restore the previous transform.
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
        renderer.ctx.DrawGeometry(
            &renderer.bell,
            renderer.set_brush(color),
            1.55,
            renderer.round_stroke.as_ref(),
        );
        renderer.ctx.SetTransform(&saved);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bell_has_a_flared_closed_body_and_a_separate_small_clapper() {
        use windows::Win32::Graphics::Direct2D::{
            D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory,
        };
        // SAFETY: a thread-local factory is used without creating a window or accessing fonts.
        let factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
        let path = create(&factory).unwrap();
        unsafe {
            assert_eq!(path.GetFigureCount().unwrap(), 2);
            let bounds = path.GetWidenedBounds(1.55, None, None, 0.1).unwrap();
            assert!(bounds.left < -5.8 && bounds.right > 5.8);
            assert!(bounds.top >= -6.9 && bounds.bottom < 7.4);
        }
    }
}
