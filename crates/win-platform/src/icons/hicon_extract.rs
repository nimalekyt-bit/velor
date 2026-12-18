use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetObjectW, HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DI_NORMAL, DrawIconEx, GetIconInfo, HICON, ICONINFO,
};

use crate::icons::ExtractedIconRgba;

fn detect_icon_size(hicon: HICON, fallback: u32) -> i32 {
    let mut info = ICONINFO::default();
    // SAFETY: Querying icon bitmap handles and releasing them immediately after inspecting BITMAP.
    let ok = unsafe { GetIconInfo(hicon, &raw mut info).is_ok() };
    if !ok {
        return fallback.clamp(16, 64) as i32;
    }
    let mut bmp = BITMAP::default();
    let sz = if !info.hbmColor.is_invalid() {
        let got = unsafe {
            GetObjectW(
                HGDIOBJ(info.hbmColor.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some((&raw mut bmp).cast()),
            )
        };
        if got > 0 {
            bmp.bmWidth.max(bmp.bmHeight.abs())
        } else {
            fallback as i32
        }
    } else if !info.hbmMask.is_invalid() {
        let got = unsafe {
            GetObjectW(
                HGDIOBJ(info.hbmMask.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some((&raw mut bmp).cast()),
            )
        };
        if got > 0 {
            bmp.bmWidth.max((bmp.bmHeight.abs() / 2).max(16))
        } else {
            fallback as i32
        }
    } else {
        fallback as i32
    };
    unsafe {
        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(info.hbmMask);
        }
    }
    sz.clamp(16, 64)
}

#[must_use]
pub fn extract_hicon_rgba(hicon_raw: isize, target_size: u32) -> Option<ExtractedIconRgba> {
    if hicon_raw == 0 {
        return None;
    }
    let hicon = HICON(hicon_raw as *mut core::ffi::c_void);
    let sz = detect_icon_size(hicon, target_size);

    // SAFETY: Creating a temporary top-down 32-bit DIB section, drawing HICON via DrawIconEx,
    // reading pixels safely, and freeing both HBITMAP and HDC before returning.
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: sz,
                biHeight: -sz,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0) else {
            let _ = DeleteDC(hdc);
            return None;
        };
        if bits_ptr.is_null() {
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(hdc);
            return None;
        }

        let byte_len = (sz as usize) * (sz as usize) * 4;
        std::ptr::write_bytes(bits_ptr.cast::<u8>(), 0, byte_len);

        let prev = SelectObject(hdc, hbmp);
        let draw_ok = DrawIconEx(hdc, 0, 0, hicon, sz, sz, 0, None, DI_NORMAL).is_ok();
        let mut buf = vec![0_u8; byte_len];
        if draw_ok {
            std::ptr::copy_nonoverlapping(bits_ptr.cast::<u8>(), buf.as_mut_ptr(), byte_len);
        }
        let _ = SelectObject(hdc, prev);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc);

        if !draw_ok {
            return None;
        }
        normalize_bgra_to_premul_rgba(&mut buf)?;
        Some(ExtractedIconRgba {
            width: sz as u32,
            height: sz as u32,
            pixels_rgba: buf,
        })
    }
}

fn normalize_bgra_to_premul_rgba(buf: &mut [u8]) -> Option<()> {
    let mut has_alpha = false;
    let mut any_rgb = false;
    let mut needs_premul = false;

    for px in buf.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        if px[3] > 0 {
            has_alpha = true;
        }
        if px[0] > 0 || px[1] > 0 || px[2] > 0 {
            any_rgb = true;
        }
        if px[0] > px[3] || px[1] > px[3] || px[2] > px[3] {
            needs_premul = true;
        }
    }
    if !has_alpha && !any_rgb {
        return None;
    }
    if !has_alpha {
        for px in buf.as_chunks_mut::<4>().0 {
            if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                px[3] = 255;
            }
        }
    } else if needs_premul {
        for px in buf.as_chunks_mut::<4>().0 {
            let a = u16::from(px[3]);
            px[0] = ((u16::from(px[0]) * a + 127) / 255) as u8;
            px[1] = ((u16::from(px[1]) * a + 127) / 255) as u8;
            px[2] = ((u16::from(px[2]) * a + 127) / 255) as u8;
        }
    }
    Some(())
}
