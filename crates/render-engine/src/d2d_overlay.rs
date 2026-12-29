use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
    ID2D1Device, ID2D1DeviceContext, ID2D1Factory, ID2D1Factory1, ID2D1RenderTarget,
    ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::core::Interface;

use crate::d2d_helpers::{create_cached_text_format, d2d_color, detect_ui_font, push_rounded_clip};

mod bell;
mod commands;
mod glyphs;
mod speaker;
mod tabular;
pub use commands::{OverlayDrawCmd, OverlayGlyph, OverlayTextAlign};

pub struct D2DOverlayRenderer {
    glyphs: glyphs::Glyphs,
    tabular: windows::Win32::Graphics::DirectWrite::IDWriteTypography,
    speaker: speaker::Geometry,
    bell: windows::Win32::Graphics::Direct2D::ID2D1PathGeometry,
    factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    ctx: ID2D1DeviceContext,
    dwrite: IDWriteFactory,
    round_stroke: Option<ID2D1StrokeStyle>,
    solid_brush: ID2D1SolidColorBrush,
    font_family: String,
    fmt_cache: RefCell<HashMap<(u16, bool, u8), IDWriteTextFormat>>,
}

impl D2DOverlayRenderer {
    pub fn new(d3d_device: &ID3D11Device) -> Result<Self, String> {
        // SAFETY: Creating single-threaded Direct2D 1.1 device context and shared DirectWrite factory.
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                .map_err(|e| e.to_string())?;
            let dxgi_dev: IDXGIDevice = d3d_device.cast().map_err(|e| e.to_string())?;
            let d2d_device = factory.CreateDevice(&dxgi_dev).map_err(|e| e.to_string())?;
            let ctx = d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .map_err(|e| e.to_string())?;
            ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dwrite: IDWriteFactory =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).map_err(|e| e.to_string())?;
            let font_family = detect_ui_font(&dwrite);
            let glyphs = glyphs::Glyphs::create(&factory).map_err(|e| e.to_string())?;
            let tabular = tabular::create(&dwrite).map_err(|e| e.to_string())?;
            let solid_brush = ctx
                .CreateSolidColorBrush(&d2d_color([1.0, 1.0, 1.0, 1.0]), None)
                .map_err(|e| e.to_string())?;
            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let round_stroke = ID2D1Factory::CreateStrokeStyle(&factory, &stroke_props, None).ok();
            let bell = bell::create(&factory).map_err(|e| e.to_string())?;
            let speaker = speaker::Geometry::create(&factory).map_err(|e| e.to_string())?;
            Ok(Self {
                glyphs,
                tabular,
                speaker,
                bell,
                factory,
                _d2d_device: d2d_device,
                ctx,
                dwrite,
                round_stroke,
                solid_brush,
                font_family,
                fmt_cache: RefCell::new(HashMap::new()),
            })
        }
    }

    pub fn draw_on_surface(&self, surface: &IDXGISurface, commands: &[OverlayDrawCmd]) {
        if commands.is_empty() {
            return;
        }
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        // SAFETY: Transient target bitmap bound to swapchain backbuffer and cleared before returning.
        unsafe {
            let Ok(bmp) = self.ctx.CreateBitmapFromDxgiSurface(surface, Some(&props)) else {
                return;
            };
            self.ctx.SetTarget(&bmp);
            self.ctx.BeginDraw();
            let mut clip_depth = 0_usize;
            for cmd in commands {
                match cmd {
                    OverlayDrawCmd::PushClipRounded { x, y, w, h, radius } => {
                        if push_rounded_clip(&self.factory, &self.ctx, *x, *y, *w, *h, *radius) {
                            clip_depth += 1;
                        }
                    }
                    OverlayDrawCmd::PopClip => {
                        if clip_depth > 0 {
                            self.ctx.PopLayer();
                            clip_depth -= 1;
                        }
                    }
                    other => self.execute_cmd(other),
                }
            }
            while clip_depth > 0 {
                self.ctx.PopLayer();
                clip_depth -= 1;
            }
            let _ = self.ctx.EndDraw(None, None);
            self.ctx.SetTarget(None);
        }
    }

    unsafe fn execute_cmd(&self, cmd: &OverlayDrawCmd) {
        if let OverlayDrawCmd::Glyph {
            kind,
            cx,
            cy,
            scale,
            color,
        } = cmd
        {
            glyphs::draw(self, *kind, (*cx, *cy, *scale), *color);
            return;
        }
        if let OverlayDrawCmd::TabularText { .. } = cmd {
            tabular::draw(self, cmd);
            return;
        }
        if let OverlayDrawCmd::Speaker {
            cx,
            cy,
            scale,
            volume,
            muted,
            color,
        } = cmd
        {
            speaker::draw(self, (*cx, *cy, *scale), *volume, *muted, *color);
            return;
        }
        if let OverlayDrawCmd::Bell {
            cx,
            cy,
            scale,
            color,
        } = cmd
        {
            bell::draw(self, *cx, *cy, *scale, *color);
            return;
        }
        unsafe { self.execute_basic_cmd(cmd) };
    }
    unsafe fn execute_basic_cmd(&self, cmd: &OverlayDrawCmd) {
        match cmd {
            OverlayDrawCmd::PushClipRounded { .. } | OverlayDrawCmd::PopClip => {}
            OverlayDrawCmd::RoundedPill {
                x,
                y,
                w,
                h,
                radius,
                fill,
                border,
            } => unsafe {
                self.draw_pill(*x, *y, *w, *h, *radius, *fill, None, *border);
            },
            OverlayDrawCmd::GradientPill {
                x,
                y,
                w,
                h,
                radius,
                top,
                bottom,
                border,
            } => unsafe {
                self.draw_pill(*x, *y, *w, *h, *radius, *top, Some(*bottom), *border);
            },
            OverlayDrawCmd::Text {
                text,
                x,
                y,
                w,
                h,
                color,
                size_px,
                bold,
                align,
            } => unsafe {
                self.draw_text(text, *x, *y, *w, *h, *color, *size_px, *bold, *align);
            },
            OverlayDrawCmd::Circle { cx, cy, r, fill } => unsafe {
                self.draw_circle(*cx, *cy, *r, 0.0, *fill, true);
            },
            OverlayDrawCmd::RadialGlow { cx, cy, r, color } => unsafe {
                crate::d2d_gradients::draw_radial_glow(&self.ctx, *cx, *cy, *r, *color);
            },
            OverlayDrawCmd::Glyph { .. }
            | OverlayDrawCmd::Bell { .. }
            | OverlayDrawCmd::Speaker { .. }
            | OverlayDrawCmd::TabularText { .. } => {}
            OverlayDrawCmd::StrokeCircle {
                cx,
                cy,
                r,
                width,
                color,
            } => unsafe {
                self.draw_circle(*cx, *cy, *r, *width, *color, false);
            },
            OverlayDrawCmd::Line {
                x1,
                y1,
                x2,
                y2,
                width,
                color,
            } => unsafe {
                self.draw_line(*x1, *y1, *x2, *y2, *width, *color);
            },
            OverlayDrawCmd::Arc {
                cx,
                cy,
                r,
                start_deg,
                sweep_deg,
                width,
                color,
            } => unsafe {
                self.draw_arc(*cx, *cy, *r, *start_deg, *sweep_deg, *width, *color);
            },
        }
    }

    unsafe fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: [f32; 4]) {
        if color[3] > 0.005 {
            let brush = self.set_brush(color);
            unsafe {
                self.ctx.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    brush,
                    width,
                    self.round_stroke.as_ref(),
                );
            }
        }
    }

    unsafe fn draw_circle(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        width: f32,
        color: [f32; 4],
        filled: bool,
    ) {
        if color[3] <= 0.005 {
            return;
        }
        let brush = self.set_brush(color);
        let e = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            if filled {
                self.ctx.FillEllipse(&e, brush);
            } else {
                self.ctx
                    .DrawEllipse(&e, brush, width, self.round_stroke.as_ref());
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_pill(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top: [f32; 4],
        bottom: Option<[f32; 4]>,
        border: [f32; 4],
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            if let Some(bot) = bottom {
                let stops = [
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: d2d_color(top),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: d2d_color(bot),
                    },
                ];
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x, y },
                    endPoint: D2D_POINT_2F { x, y: y + h },
                };
                if let Ok(col) = ID2D1RenderTarget::CreateGradientStopCollection(
                    &self.ctx,
                    &stops,
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                ) && let Ok(brush) = self.ctx.CreateLinearGradientBrush(&props, None, &col)
                {
                    self.ctx.FillRoundedRectangle(&rr, &brush);
                }
            } else if top[3] > 0.005 {
                let brush = self.set_brush(top);
                self.ctx.FillRoundedRectangle(&rr, brush);
            }
            if border[3] > 0.005 {
                let brush = self.set_brush(border);
                self.ctx.DrawRoundedRectangle(&rr, brush, 1.0, None);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_arc(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        start_deg: f32,
        sweep_deg: f32,
        width: f32,
        color: [f32; 4],
    ) {
        if color[3] <= 0.005 || r <= 0.2 {
            return;
        }
        let a0 = start_deg.to_radians();
        let a1 = (start_deg + sweep_deg).to_radians();
        let p0 = D2D_POINT_2F {
            x: cx + r * a0.cos(),
            y: cy + r * a0.sin(),
        };
        let p1 = D2D_POINT_2F {
            x: cx + r * a1.cos(),
            y: cy + r * a1.sin(),
        };
        unsafe {
            let Ok(geom) = self.factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geom.Open() else {
                return;
            };
            sink.BeginFigure(
                p0,
                windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_HOLLOW,
            );
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: p1,
                size: D2D_SIZE_F {
                    width: r,
                    height: r,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if sweep_deg.abs() > 180.0 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                let brush = self.set_brush(color);
                self.ctx
                    .DrawGeometry(&geom, brush, width, self.round_stroke.as_ref());
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: [f32; 4],
        size_px: f32,
        bold: bool,
        align: OverlayTextAlign,
    ) {
        if color[3] > 0.005
            && let Some(fmt) = self.cached_text_format(size_px, bold, align)
        {
            let brush = self.set_brush(color);
            let wide: Vec<u16> = text.encode_utf16().collect();
            let rect = D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            unsafe {
                self.ctx.DrawText(
                    &wide,
                    &fmt,
                    &rect,
                    brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    Default::default(),
                );
            }
        }
    }

    fn set_brush(&self, c: [f32; 4]) -> &ID2D1SolidColorBrush {
        unsafe { self.solid_brush.SetColor(&d2d_color(c)) };
        &self.solid_brush
    }

    #[must_use]
    pub fn measure_text_width(&self, text: &str, size_px: f32, bold: bool) -> Option<f32> {
        let fmt = self.cached_text_format(size_px, bold, OverlayTextAlign::Left)?;
        crate::d2d_helpers::measure_text_width(&self.dwrite, &fmt, text)
    }

    fn cached_text_format(
        &self,
        size_px: f32,
        bold: bool,
        align: OverlayTextAlign,
    ) -> Option<IDWriteTextFormat> {
        let key = ((size_px.max(8.0) * 4.0).round() as u16, bold, align as u8);
        if let Some(fmt) = self.fmt_cache.borrow().get(&key) {
            return Some(fmt.clone());
        }
        let fmt = create_cached_text_format(
            &self.dwrite,
            &self.font_family,
            f32::from(key.0) * 0.25,
            bold,
            key.2,
        )
        .ok()?;
        self.fmt_cache.borrow_mut().insert(key, fmt.clone());
        Some(fmt)
    }
}
