use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1Device,
    ID2D1DeviceContext, ID2D1Factory1, ID2D1SolidColorBrush,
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
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: [f32; 4],
    },
}

pub struct D2DOverlayRenderer {
    _factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    ctx: ID2D1DeviceContext,
    dwrite: IDWriteFactory,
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
            Ok(Self {
                _factory: factory,
                _d2d_device: d2d_device,
                ctx,
                dwrite,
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
            } => unsafe { self.draw_pill(*x, *y, *w, *h, *radius, *fill, *border) },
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
            } => unsafe { self.draw_text(text, *x, *y, *w, *h, *color, *size_px, *bold, *align) },
            OverlayDrawCmd::Circle { cx, cy, r, fill } => {
                if fill[3] > 0.005
                    && let Ok(brush) = self.solid_brush(*fill)
                {
                    let ellipse = D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: *cx, y: *cy },
                        radiusX: *r,
                        radiusY: *r,
                    };
                    unsafe { self.ctx.FillEllipse(&ellipse, &brush) };
                }
            }
            OverlayDrawCmd::Line {
                x1,
                y1,
                x2,
                y2,
                width,
                color,
            } => {
                if color[3] > 0.005
                    && let Ok(brush) = self.solid_brush(*color)
                {
                    unsafe {
                        self.ctx.DrawLine(
                            D2D_POINT_2F { x: *x1, y: *y1 },
                            D2D_POINT_2F { x: *x2, y: *y2 },
                            &brush,
                            *width,
                            None,
                        );
                    }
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
        fill: [f32; 4],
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
        if fill[3] > 0.005
            && let Ok(brush) = self.solid_brush(fill)
        {
            unsafe { self.ctx.FillRoundedRectangle(&rr, &brush) };
        }
        if border[3] > 0.005
            && let Ok(brush) = self.solid_brush(border)
        {
            unsafe { self.ctx.DrawRoundedRectangle(&rr, &brush, 1.0, None) };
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
        let color = D2D1_COLOR_F {
            r: c[0],
            g: c[1],
            b: c[2],
            a: c[3],
        };
        unsafe { self.ctx.CreateSolidColorBrush(&color, None) }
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
