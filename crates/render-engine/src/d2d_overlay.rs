use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1CreateFactory, ID2D1Device, ID2D1DeviceContext,
    ID2D1Factory, ID2D1Factory1, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::core::{Interface, w};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayTextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub enum OverlayDrawCmd {
    RoundedPill {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: [f32; 4],
        border: [f32; 4],
    },
    GradientPill {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top: [f32; 4],
        bottom: [f32; 4],
        border: [f32; 4],
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: [f32; 4],
        size_px: f32,
        bold: bool,
        align: OverlayTextAlign,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        fill: [f32; 4],
    },
    StrokeCircle {
        cx: f32,
        cy: f32,
        r: f32,
        width: f32,
        color: [f32; 4],
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: [f32; 4],
    },
    Arc {
        cx: f32,
        cy: f32,
        r: f32,
        start_deg: f32,
        sweep_deg: f32,
        width: f32,
        color: [f32; 4],
    },
}

pub struct D2DOverlayRenderer {
    factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    ctx: ID2D1DeviceContext,
    dwrite: IDWriteFactory,
    round_stroke: Option<ID2D1StrokeStyle>,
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
            let dwrite: IDWriteFactory =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).map_err(|e| e.to_string())?;
            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let round_stroke = ID2D1Factory::CreateStrokeStyle(&factory, &stroke_props, None).ok();
            Ok(Self {
                factory,
                _d2d_device: d2d_device,
                ctx,
                dwrite,
                round_stroke,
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
            for cmd in commands {
                self.execute_cmd(cmd);
            }
            let _ = self.ctx.EndDraw(None, None);
            self.ctx.SetTarget(None);
        }
    }

    unsafe fn execute_cmd(&self, cmd: &OverlayDrawCmd) {
        match cmd {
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
        if color[3] > 0.005
            && let Ok(brush) = self.solid_brush(color)
        {
            unsafe {
                self.ctx.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    &brush,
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
        if let Ok(brush) = self.solid_brush(color) {
            let e = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            unsafe {
                if filled {
                    self.ctx.FillEllipse(&e, &brush);
                } else {
                    self.ctx
                        .DrawEllipse(&e, &brush, width, self.round_stroke.as_ref());
                }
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
            } else if top[3] > 0.005
                && let Ok(brush) = self.solid_brush(top)
            {
                self.ctx.FillRoundedRectangle(&rr, &brush);
            }
            if border[3] > 0.005
                && let Ok(brush) = self.solid_brush(border)
            {
                self.ctx.DrawRoundedRectangle(&rr, &brush, 1.0, None);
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
            sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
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
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok()
                && let Ok(brush) = self.solid_brush(color)
            {
                self.ctx
                    .DrawGeometry(&geom, &brush, width, self.round_stroke.as_ref());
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
            && let Ok(fmt) = self.text_format(size_px, bold, align)
            && let Ok(brush) = self.solid_brush(color)
        {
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
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    Default::default(),
                );
            }
        }
    }

    fn solid_brush(&self, c: [f32; 4]) -> windows::core::Result<ID2D1SolidColorBrush> {
        unsafe { self.ctx.CreateSolidColorBrush(&d2d_color(c), None) }
    }

    fn text_format(
        &self,
        size_px: f32,
        bold: bool,
        align: OverlayTextAlign,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let weight = if bold {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        };
        unsafe {
            let fmt = self.dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size_px.max(8.0),
                w!("en-us"),
            )?;
            let dwrite_align = match align {
                OverlayTextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                OverlayTextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                OverlayTextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let _ = fmt.SetTextAlignment(dwrite_align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trim, Some(&ellipsis));
            }
            Ok(fmt)
        }
    }
}

const fn d2d_color(c: [f32; 4]) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c[0],
        g: c[1],
        b: c[2],
        a: c[3],
    }
}
