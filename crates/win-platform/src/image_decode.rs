use core_types::PhysicalRect;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICBitmapFrameDecode,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::PCWSTR;

struct CachedWallpaper {
    path: String,
    width: i32,
    height: i32,
    bgra: Vec<u8>,
}

static WALLPAPER_CACHE: OnceLock<Mutex<Option<CachedWallpaper>>> = OnceLock::new();

pub fn invalidate_wallpaper_cache() {
    if let Some(lock) = WALLPAPER_CACHE.get()
        && let Ok(mut guard) = lock.lock()
    {
        *guard = None;
    }
}

#[must_use]
pub fn decode_image_scaled_rgba(path: &Path, dst_w: u32, dst_h: u32) -> Option<Vec<u8>> {
    if dst_w == 0 || dst_h == 0 || !path.exists() {
        return None;
    }
    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: Standard WIC factory decoder -> Fant scaler -> RGBA32 format converter pipeline.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = factory
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        scale_frame_to_rgba(&factory, &frame, dst_w, dst_h)
    }
}

#[must_use]
pub fn decode_bytes_scaled_rgba(bytes: &[u8], dst_w: u32, dst_h: u32) -> Option<Vec<u8>> {
    if bytes.is_empty() || dst_w == 0 || dst_h == 0 {
        return None;
    }
    // SAFETY: WIC stream over caller slice lives strictly inside this function call.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        scale_frame_to_rgba(&factory, &frame, dst_w, dst_h)
    }
}

unsafe fn scale_frame_to_rgba(
    factory: &IWICImagingFactory,
    frame: &IWICBitmapFrameDecode,
    dst_w: u32,
    dst_h: u32,
) -> Option<Vec<u8>> {
    unsafe {
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(frame, dst_w, dst_h, WICBitmapInterpolationModeFant)
            .ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let stride = dst_w * 4;
        let mut rgba = vec![0_u8; (stride * dst_h) as usize];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut rgba)
            .ok()?;
        premultiply_rgba(&mut rgba);
        Some(rgba)
    }
}

pub fn apply_rounded_rect_mask(rgba: &mut [u8], w: u32, h: u32, radius: f32) {
    let hw = w as f32 * 0.5;
    let hh = h as f32 * 0.5;
    let r = radius.min(hw.min(hh));
    for y in 0..h {
        for x in 0..w {
            let px = (x as f32 + 0.5 - hw).abs() - (hw - r);
            let py = (y as f32 + 0.5 - hh).abs() - (hh - r);
            let out_d =
                (px.max(0.0).powi(2) + py.max(0.0).powi(2)).sqrt() + px.max(py).min(0.0) - r;
            let cov = (0.5 - out_d).clamp(0.0, 1.0);
            if cov < 0.999 {
                let off = ((y * w + x) * 4) as usize;
                if let Some(pixel) = rgba.get_mut(off..off + 4) {
                    pixel[0] = (f32::from(pixel[0]) * cov).round() as u8;
                    pixel[1] = (f32::from(pixel[1]) * cov).round() as u8;
                    pixel[2] = (f32::from(pixel[2]) * cov).round() as u8;
                    pixel[3] = (f32::from(pixel[3]) * cov).round() as u8;
                }
            }
        }
    }
}

#[must_use]
pub fn dominant_vibrant_rgb(rgba: &[u8]) -> [f32; 3] {
    let (mut sr, mut sg, mut sb, mut sw) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
    for px in rgba.as_chunks::<4>().0.iter().step_by(4) {
        if px[3] < 180 {
            continue;
        }
        let r = f32::from(px[0]) / 255.0;
        let g = f32::from(px[1]) / 255.0;
        let b = f32::from(px[2]) / 255.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 0.05 {
            (max_c - min_c) / max_c
        } else {
            0.0
        };
        let w = 0.15 + sat * sat * max_c * 2.5;
        sr += r * w;
        sg += g * w;
        sb += b * w;
        sw += w;
    }
    if sw <= 0.001 {
        return [0.35, 0.58, 0.96];
    }
    [
        (sr / sw).clamp(0.15, 0.98),
        (sg / sw).clamp(0.15, 0.98),
        (sb / sw).clamp(0.15, 0.98),
    ]
}

fn premultiply_rgba(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(px[3]);
        if a < 255 {
            px[0] = ((u16::from(px[0]) * a + 127) / 255) as u8;
            px[1] = ((u16::from(px[1]) * a + 127) / 255) as u8;
            px[2] = ((u16::from(px[2]) * a + 127) / 255) as u8;
        }
    }
}

#[must_use]
pub fn sample_wallpaper_roi_bgra(roi: PhysicalRect, mon: PhysicalRect) -> Option<Vec<u8>> {
    let rw = roi.width();
    let rh = roi.height();
    let mw = mon.width();
    let mh = mon.height();
    if rw <= 0 || rh <= 0 || mw <= 0 || mh <= 0 {
        return None;
    }
    let wp_path = crate::wallpaper::query_current_wallpaper()?;
    let cache = WALLPAPER_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().ok()?;

    let valid = guard
        .as_ref()
        .is_some_and(|c| c.path == wp_path && c.width == mw && c.height == mh);
    if !valid {
        let mut bgra = decode_image_scaled_rgba(Path::new(&wp_path), mw as u32, mh as u32)?;
        for px in bgra.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            px[3] = 255;
        }
        *guard = Some(CachedWallpaper {
            path: wp_path,
            width: mw,
            height: mh,
            bgra,
        });
    }

    let cached = guard.as_ref()?;
    let mut out = vec![0_u8; (rw * rh * 4) as usize];
    let full_row = roi.left >= mon.left && roi.right <= mon.right;
    for row in 0..rh {
        let sy = (roi.top + row - mon.top).clamp(0, mh - 1) as usize;
        let dst_row_off = (row * rw * 4) as usize;
        if full_row {
            let sx = (roi.left - mon.left) as usize;
            let s_off = (sy * mw as usize + sx) * 4;
            let bytes = rw as usize * 4;
            out[dst_row_off..dst_row_off + bytes]
                .copy_from_slice(&cached.bgra[s_off..s_off + bytes]);
        } else {
            for col in 0..rw {
                let sx = (roi.left + col - mon.left).clamp(0, mw - 1) as usize;
                let s_off = (sy * mw as usize + sx) * 4;
                let d_off = dst_row_off + col as usize * 4;
                out[d_off..d_off + 4].copy_from_slice(&cached.bgra[s_off..s_off + 4]);
            }
        }
    }
    Some(out)
}
