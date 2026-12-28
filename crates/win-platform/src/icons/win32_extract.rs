use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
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
        struct Apartment;
        impl Drop for Apartment {
            fn drop(&mut self) {
                // SAFETY: only constructed after successful apartment initialization.
                unsafe { CoUninitialize() }
            }
        }
        let _apartment = CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .is_ok()
            .then_some(())
            .map(|_| Apartment);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let hbmp = factory
            .GetImage(SIZE { cx: sz, cy: sz }, SIIGBF_ICONONLY)
            .ok()?;
        let result = hbitmap_to_rgba(hbmp);
        let _ = DeleteObject(hbmp);
        result
    }
}

unsafe fn hbitmap_to_rgba(hbmp: HBITMAP) -> Option<ExtractedIconRgba> {
    // Shell providers may return a smaller frame than requested, and
    // GetDIBits requires the source bitmap to be unselected.
    let mut info = BITMAP::default();
    let bytes = unsafe {
        GetObjectW(
            HGDIOBJ(hbmp.0),
            size_of::<BITMAP>() as i32,
            Some((&raw mut info).cast()),
        )
    };
    let width = info.bmWidth.unsigned_abs();
    let height = info.bmHeight.unsigned_abs();
    if bytes == 0 || !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
        return None;
    }
    let hdc = unsafe { CreateCompatibleDC(None) };
    if hdc.is_invalid() {
        return None;
    }

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bgra = vec![0_u8; (width * height * 4) as usize];
    let lines = unsafe {
        GetDIBits(
            hdc,
            hbmp,
            0,
            height,
            Some(bgra.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    unsafe {
        let _ = DeleteDC(hdc);
    }

    if lines != height as i32 {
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
        width,
        height,
        pixels_rgba: bgra,
    })
}
