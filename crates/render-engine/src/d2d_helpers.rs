use std::mem::ManuallyDrop;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
    D2D1_ROUNDED_RECT, ID2D1DeviceContext, ID2D1Factory1, ID2D1Geometry,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteFactory,
    IDWriteFontCollection, IDWriteTextFormat,
};
use windows::core::HSTRING;

#[must_use]
pub fn detect_ui_font(dwrite: &IDWriteFactory) -> String {
    let candidates = ["SF Pro Text", "Segoe UI Variable Text", "Segoe UI"];
    // SAFETY: Querying installed system fonts via DirectWrite.
    unsafe {
        let mut collection: Option<IDWriteFontCollection> = None;
        if dwrite
            .GetSystemFontCollection(&mut collection, false)
            .is_ok()
            && let Some(col) = collection
        {
            for name in candidates {
                let mut index = 0_u32;
                let mut exists = false.into();
                let hname = HSTRING::from(name);
                if col.FindFamilyName(&hname, &mut index, &mut exists).is_ok() && exists.as_bool() {
                    return name.to_owned();
                }
            }
        }
    }
    "Segoe UI".to_owned()
}

pub fn create_cached_text_format(
    dwrite: &IDWriteFactory,
    font_family: &str,
    size_px: f32,
    bold: bool,
    align_code: u8,
) -> windows::core::Result<IDWriteTextFormat> {
    let weight = if bold {
        DWRITE_FONT_WEIGHT_SEMI_BOLD
    } else {
        DWRITE_FONT_WEIGHT_NORMAL
    };
    let hfamily = HSTRING::from(font_family);
    let hloc = HSTRING::from("en-us");
    // SAFETY: Standard DirectWrite format construction with ellipsis trimming.
    unsafe {
        let fmt = dwrite.CreateTextFormat(
            &hfamily,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size_px.max(8.0),
            &hloc,
        )?;
        let dwrite_align = match align_code {
            1 => DWRITE_TEXT_ALIGNMENT_CENTER,
            2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
            _ => DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        let _ = fmt.SetTextAlignment(dwrite_align);
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        if let Ok(ellipsis) = dwrite.CreateEllipsisTrimmingSign(&fmt) {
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

pub unsafe fn push_rounded_clip(
    factory: &ID2D1Factory1,
    ctx: &ID2D1DeviceContext,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
) -> bool {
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
    // SAFETY: Creating rounded rectangle geometry and pushing D2D layer mask (popped by caller).
    unsafe {
        let Ok(geom) = factory.CreateRoundedRectangleGeometry(&rr) else {
            return false;
        };
        let mask_geom: ID2D1Geometry = geom.into();
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F {
                left: f32::NEG_INFINITY,
                top: f32::NEG_INFINITY,
                right: f32::INFINITY,
                bottom: f32::INFINITY,
            },
            geometricMask: ManuallyDrop::new(Some(mask_geom)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        ctx.PushLayer(&params, None);
        drop(ManuallyDrop::into_inner(params.geometricMask));
        true
    }
}

pub fn measure_text_width(
    dwrite: &IDWriteFactory,
    fmt: &IDWriteTextFormat,
    text: &str,
) -> Option<f32> {
    if text.is_empty() {
        return Some(0.0);
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: Measuring text width using DirectWrite text layout with generous max bounds.
    unsafe {
        let layout = dwrite.CreateTextLayout(&wide, fmt, 4096.0, 256.0).ok()?;
        let mut metrics = std::mem::zeroed();
        layout.GetMetrics(&mut metrics).ok()?;
        Some(metrics.widthIncludingTrailingWhitespace)
    }
}

pub const fn d2d_color(c: [f32; 4]) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c[0],
        g: c[1],
        b: c[2],
        a: c[3],
    }
}
