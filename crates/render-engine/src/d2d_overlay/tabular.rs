use super::*;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_TEXT_RANGE,
    IDWriteTypography,
};
pub(super) fn create(factory: &IDWriteFactory) -> windows::core::Result<IDWriteTypography> {
    unsafe {
        let typography = factory.CreateTypography()?;
        typography.AddFontFeature(DWRITE_FONT_FEATURE {
            nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
            parameter: 1,
        })?;
        Ok(typography)
    }
}
pub(super) fn draw(renderer: &D2DOverlayRenderer, command: &OverlayDrawCmd) {
    let OverlayDrawCmd::TabularText {
        text,
        x,
        y,
        w,
        h,
        color,
        size_px,
        bold,
        align,
    } = command
    else {
        return;
    };
    if color[3] <= 0.005 {
        return;
    }
    let Some(format) = renderer.cached_text_format(*size_px, *bold, *align) else {
        return;
    };
    let wide: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the typography and layout are local to the renderer. UTF-16 length matches the range.
    unsafe {
        let Ok(layout) = renderer.dwrite.CreateTextLayout(&wide, &format, *w, *h) else {
            return;
        };
        let _ = layout.SetTypography(
            &renderer.tabular,
            DWRITE_TEXT_RANGE {
                startPosition: 0,
                length: wide.len() as u32,
            },
        );
        renderer.ctx.DrawTextLayout(
            D2D_POINT_2F { x: *x, y: *y },
            &layout,
            renderer.set_brush(*color),
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
}
