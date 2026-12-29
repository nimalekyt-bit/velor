//! Packed clipboard DIBs have no BITMAPFILEHEADER. Validate the complete
//! pixel region before allocating and never treat padding bytes as pixels.
use super::Content;

const V5: usize = 124;
const MASKS: [u32; 4] = [0xff0000, 0xff00, 0xff, 0xff000000];
const MAX_PIXELS: usize = 4 * 1024 * 1024;
pub(super) const MAX_BYTES: usize = MAX_PIXELS * 4 + V5;

fn word(buf: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes(buf.get(pos..pos + 4)?.try_into().ok()?))
}

fn layout(buf: &[u8], header: usize, bpp: usize) -> Option<(usize, bool)> {
    if !matches!(header, 40 | 52 | 56 | 108 | V5) || word(buf, 32)? != 0 {
        return None;
    }
    // A color profile can relocate the pixels in a packed V5 bitmap.
    if header == V5 && (word(buf, 112)? != 0 || word(buf, 116)? != 0) {
        return None;
    }
    match word(buf, 16)? {
        0 if matches!(bpp, 3 | 4) => Some((header, false)),
        mode @ (3 | 6) if bpp == 4 => {
            for (n, expected) in MASKS[..3].iter().enumerate() {
                if word(buf, 40 + 4 * n)? != *expected {
                    return None;
                }
            }
            let alpha = header >= 56 || mode == 6;
            let mask = if alpha { word(buf, 52)? } else { 0 };
            if (mask != 0 && mask != MASKS[3]) || (mode == 6 && mask == 0) {
                return None;
            }
            Some((header.max(if alpha { 56 } else { 52 }), mask != 0))
        }
        _ => None,
    }
}

pub(super) fn decode(buf: &[u8]) -> Option<Content> {
    let header = word(buf, 0)? as usize;
    let w = word(buf, 4)? as usize;
    let signed_h = word(buf, 8)? as i32;
    let h = signed_h.unsigned_abs() as usize;
    if w == 0 || h == 0 || w > 16384 || h > 16384 || w.checked_mul(h)? > MAX_PIXELS {
        return None;
    }
    let spec = word(buf, 12)?;
    if spec & 0xffff != 1 || !matches!(spec >> 16, 24 | 32) {
        return None;
    }
    let bpp = (spec >> 16) as usize / 8;
    let (offset, alpha) = layout(buf, header, bpp)?;
    let stride = (w * bpp).next_multiple_of(4);
    let data = buf.get(offset..offset + stride * h)?;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let row = if signed_h < 0 { y } else { h - 1 - y };
        let start = row * stride;
        for pixel in data[start..start + w * bpp].chunks_exact(bpp) {
            let a = if alpha { pixel[3] } else { 255 };
            let color = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
            rgba.extend([color(pixel[2]), color(pixel[1]), color(pixel[0]), a]);
        }
    }
    Some(Content::Image {
        width: w as u32,
        height: h as u32,
        rgba,
    })
}

pub(super) fn encode(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let pixels = (w as usize).checked_mul(h as usize)?;
    if pixels == 0 || pixels > MAX_PIXELS || pixels * 4 != rgba.len() {
        return None;
    }
    let mut dib = Vec::with_capacity(V5 + rgba.len());
    for value in [
        V5 as u32,
        w,
        h,
        (32 << 16) | 1,
        3,
        rgba.len() as u32,
        0,
        0,
        0,
        0,
        MASKS[0],
        MASKS[1],
        MASKS[2],
        MASKS[3],
        0x7352_4742, // LCS_sRGB
    ] {
        dib.extend(value.to_le_bytes());
    }
    dib.resize(V5, 0);
    dib[108] = 4; // LCS_GM_IMAGES
    for row in rgba.chunks_exact(w as usize * 4).rev() {
        for px in row.as_chunks::<4>().0 {
            let a = u16::from(px[3]);
            let straight = |c: u8| {
                (u16::from(c) * 255 + a / 2)
                    .checked_div(a)
                    .unwrap_or(0)
                    .min(255) as u8
            };
            dib.extend([straight(px[2]), straight(px[1]), straight(px[0]), px[3]]);
        }
    }
    Some(dib)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb() -> Vec<u8> {
        let mut b = vec![0; 40];
        b[0] = 40;
        b[4] = 1;
        b[8] = 2;
        b[12] = 1;
        b[14] = 24;
        b.extend([12, 11, 10, 7, 3, 2, 1, 9]);
        b
    }

    #[test]
    fn row_order_padding_and_rgbx_are_handled() {
        let mut buf = rgb();
        for bits in [24, 32] {
            buf[14] = bits;
            let Some(Content::Image { rgba, .. }) = decode(&buf) else {
                panic!()
            };
            assert_eq!(rgba, [1, 2, 3, 255, 10, 11, 12, 255]);
        }
        buf[8..12].copy_from_slice(&(-2i32).to_le_bytes());
        let Some(Content::Image { rgba, .. }) = decode(&buf) else {
            panic!()
        };
        assert_eq!(rgba, [10, 11, 12, 255, 1, 2, 3, 255]);
    }

    #[test]
    fn v5_round_trip_preserves_premultiplied_pixels() {
        let bytes = [97, 60, 1, 128, 0, 0, 0, 0, 3, 4, 255, 255, 16, 50, 60, 70];
        let mut dib = encode(2, 2, &bytes).unwrap();
        let Some(Content::Image {
            width,
            height,
            rgba,
        }) = decode(&dib)
        else {
            panic!()
        };
        assert_eq!((width, height), (2, 2));
        assert_eq!(rgba, bytes);
        for n in 0..dib.len() {
            assert!(decode(&dib[..n]).is_none());
        }
        for index in [40, 44, 48, 52, 112, 116] {
            dib[index] ^= 1;
            assert!(decode(&dib).is_none());
            dib[index] ^= 1;
        }
    }

    #[test]
    fn malformed_and_oversized_dibs_are_rejected() {
        assert!(encode(u32::MAX, u32::MAX, &[]).is_none());
        assert!(encode(1, 1, &[1; 3]).is_none());
        for (at, value) in [
            (0, 39u32),
            (4, 0),
            (4, u32::MAX),
            (8, 0x80000000),
            (8, 0),
            (12, 2),
            (16, 1),
            (16, 3),
            (32, 1),
        ] {
            let mut buf = rgb();
            buf[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(decode(&buf).is_none());
        }
    }
}
