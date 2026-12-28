use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D1_GRADIENT_STOP};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
    ID2D1DeviceContext, ID2D1RenderTarget,
};

use crate::d2d_helpers::d2d_color;

/// Renders a true smooth Gaussian-like radial glow using a 4-stop Direct2D radial gradient brush.
pub unsafe fn draw_radial_glow(
    ctx: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    r: f32,
    color: [f32; 4],
) {
    if color[3] <= 0.005 || r <= 0.5 {
        return;
    }
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: d2d_color([color[0], color[1], color[2], color[3]]),
        },
        D2D1_GRADIENT_STOP {
            position: 0.34,
            color: d2d_color([color[0], color[1], color[2], color[3] * 0.50]),
        },
        D2D1_GRADIENT_STOP {
            position: 0.68,
            color: d2d_color([color[0], color[1], color[2], color[3] * 0.14]),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: d2d_color([color[0], color[1], color[2], 0.0]),
        },
    ];
    let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
        center: D2D_POINT_2F { x: cx, y: cy },
        gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
        radiusX: r,
        radiusY: r,
    };
    let e = D2D1_ELLIPSE {
        point: D2D_POINT_2F { x: cx, y: cy },
        radiusX: r,
        radiusY: r,
    };
    // SAFETY: Creating transient radial gradient brush from clamped stops and drawing ellipse.
    unsafe {
        if let Ok(col) = ID2D1RenderTarget::CreateGradientStopCollection(
            ctx,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        ) && let Ok(brush) = ctx.CreateRadialGradientBrush(&props, None, &col)
        {
            ctx.FillEllipse(&e, &brush);
        }
    }
}
