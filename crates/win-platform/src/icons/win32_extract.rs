use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, HBITMAP, SelectObject,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::core::PCWSTR;

use crate::icons::ExtractedIconRgba;

#[must_use]
pub fn extract_jumbo_icon(path_str: &str, target_size: u32) -> Option<ExtractedIconRgba> {
    let path = Path::new(path_str);
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let sz = target_size.clamp(32, 256) as i32;

    // SAFETY: Using IShellItemImageFactory + GetDIBits and releasing all GDI objects before returning.
    // Note: combining SIIGBF_ICONONLY with BIGGERSIZEOK|RESIZETOFIT returns E_FAIL on Windows Shell,
    // so we use clean SIIGBF_ICONONLY and trim Windows' Jumbo placeholder margin in macos_style.rs.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let hbmp = factory
            .GetImage(SIZE { cx: sz, cy: sz }, SIIGBF_ICONONLY)
            .ok()?;
        let result = hbitmap_to_rgba(hbmp, sz as u32);
        let _ = DeleteObject(hbmp);
        result
    }
}

unsafe fn hbitmap_to_rgba(hbmp: HBITMAP, size: u32) -> Option<ExtractedIconRgba> {
    let hdc = unsafe { CreateCompatibleDC(None) };
    if hdc.is_invalid() {
        return None;
    }

    let prev = unsafe { SelectObject(hdc, hbmp) };
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bgra = vec![0_u8; (size * size * 4) as usize];
    let lines = unsafe {
        GetDIBits(
            hdc,
            hbmp,
            0,
            size,
            Some(bgra.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    unsafe {
        let _ = SelectObject(hdc, prev);
        let _ = DeleteDC(hdc);
    }

    if lines == 0 {
        return None;
    }

    // Convert BGRA -> premultiplied RGBA safely.
    let mut has_alpha = false;
    let mut needs_premul = false;
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        if px[3] > 0 {
            has_alpha = true;
        }
        if px[0] > px[3] || px[1] > px[3] || px[2] > px[3] {
            needs_premul = true;
        }
    }

    if !has_alpha {
        for px in bgra.as_chunks_mut::<4>().0 {
            if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                px[3] = 255;
            }
        }
    } else if needs_premul {
        for px in bgra.as_chunks_mut::<4>().0 {
            let a = u16::from(px[3]);
            px[0] = ((u16::from(px[0]) * a + 127) / 255) as u8;
            px[1] = ((u16::from(px[1]) * a + 127) / 255) as u8;
            px[2] = ((u16::from(px[2]) * a + 127) / 255) as u8;
        }
    }

    Some(ExtractedIconRgba {
        width: size,
        height: size,
        pixels_rgba: bgra,
    })
}
