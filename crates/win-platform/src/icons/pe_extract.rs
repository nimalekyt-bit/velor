use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{
    FindResourceW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW,
    LoadResource, LockResource, SizeofResource,
};
use windows::core::PCWSTR;

use crate::icons::ExtractedIconRgba;
use crate::image_decode::decode_bytes_scaled_rgba;

const RT_ICON_ID: usize = 3;
const RT_GROUP_ICON_ID: usize = 14;
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Extracts the largest embedded PNG icon frame (e.g. 256×256) directly from a PE executable.
/// Falls back cleanly to `None` when an exe only ships legacy BMP icon resources.
#[must_use]
pub fn extract_largest_pe_png_icon(exe_path: &str, target_size: u32) -> Option<ExtractedIconRgba> {
    let path = Path::new(exe_path);
    if !path.exists() {
        return None;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase);
    if matches!(ext.as_deref(), Some("ico")) {
        return extract_largest_ico_png(path, target_size);
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: Loading PE resource-only view without executing DllMain; FreeLibrary runs before return.
    unsafe {
        let Ok(hmod) = LoadLibraryExW(
            PCWSTR(wide.as_ptr()),
            None,
            LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
        ) else {
            return None;
        };
        let result = find_best_png_in_module(hmod, target_size);
        let _ = FreeLibrary(hmod);
        result
    }
}

unsafe fn find_best_png_in_module(
    hmod: windows::Win32::Foundation::HMODULE,
    target_size: u32,
) -> Option<ExtractedIconRgba> {
    // SAFETY: Probing standard RT_GROUP_ICON resource IDs (1..=32 or MAINICON).
    let mut best: Option<(u32, u16)> = None;
    let group_ids: [u16; 16] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 101, 102, 103, 128, 129, 32512,
    ];
    for gid in group_ids {
        let hrsrc = unsafe {
            FindResourceW(
                hmod,
                PCWSTR(usize::from(gid) as *const u16),
                PCWSTR(RT_GROUP_ICON_ID as *const u16),
            )
        };
        if hrsrc.is_invalid() {
            continue;
        }
        let Some(bytes) = (unsafe { read_resource_bytes(hmod, hrsrc) }) else {
            continue;
        };
        if let Some((dim, res_id)) = pick_largest_group_entry(bytes)
            && best.is_none_or(|(bd, _)| dim > bd)
        {
            best = Some((dim, res_id));
        }
        if best.is_some_and(|(d, _)| d >= 256) {
            break;
        }
    }
    let (_, icon_id) = best?;
    let hrsrc = unsafe {
        FindResourceW(
            hmod,
            PCWSTR(usize::from(icon_id) as *const u16),
            PCWSTR(RT_ICON_ID as *const u16),
        )
    };
    if hrsrc.is_invalid() {
        return None;
    }
    let raw = unsafe { read_resource_bytes(hmod, hrsrc)? };
    if raw.len() < 8 || &raw[..8] != PNG_MAGIC {
        return None;
    }
    let sz = target_size.clamp(64, 256);
    let mut pixels = decode_bytes_scaled_rgba(raw, sz, sz)?;
    premultiply_rgba(&mut pixels);
    Some(ExtractedIconRgba {
        width: sz,
        height: sz,
        pixels_rgba: pixels,
    })
}

fn pick_largest_group_entry(bytes: &[u8]) -> Option<(u32, u16)> {
    // GRPICONDIR: 6-byte header + count * 14-byte GRPICONDIRENTRY.
    if bytes.len() < 6 {
        return None;
    }
    let res_type = u16::from_le_bytes([bytes[2], bytes[3]]);
    if res_type != 1 {
        return None;
    }
    let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
    let mut best: Option<(u32, u16)> = None;
    for i in 0..count {
        let off = 6 + i * 14;
        if off + 14 > bytes.len() {
            break;
        }
        let w = if bytes[off] == 0 {
            256_u32
        } else {
            u32::from(bytes[off])
        };
        let h = if bytes[off + 1] == 0 {
            256_u32
        } else {
            u32::from(bytes[off + 1])
        };
        let res_id = u16::from_le_bytes([bytes[off + 12], bytes[off + 13]]);
        let dim = w.max(h);
        if dim >= 64 && best.is_none_or(|(bd, _)| dim > bd) {
            best = Some((dim, res_id));
        }
    }
    best
}

fn extract_largest_ico_png(path: &Path, target_size: u32) -> Option<ExtractedIconRgba> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 6 || u16::from_le_bytes([bytes[2], bytes[3]]) != 1 {
        return None;
    }
    let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
    let mut best: Option<(u32, &[u8])> = None;
    for i in 0..count {
        let off = 6 + i * 16;
        if off + 16 > bytes.len() {
            break;
        }
        let w = if bytes[off] == 0 {
            256_u32
        } else {
            u32::from(bytes[off])
        };
        let h = if bytes[off + 1] == 0 {
            256_u32
        } else {
            u32::from(bytes[off + 1])
        };
        let sz_bytes = u32::from_le_bytes([
            bytes[off + 8],
            bytes[off + 9],
            bytes[off + 10],
            bytes[off + 11],
        ]) as usize;
        let img_off = u32::from_le_bytes([
            bytes[off + 12],
            bytes[off + 13],
            bytes[off + 14],
            bytes[off + 15],
        ]) as usize;
        if img_off + sz_bytes > bytes.len() || sz_bytes < 8 {
            continue;
        }
        let slice = &bytes[img_off..img_off + sz_bytes];
        let dim = w.max(h);
        if &slice[..8] == PNG_MAGIC && best.is_none_or(|(bd, _)| dim > bd) {
            best = Some((dim, slice));
        }
    }
    let (_, png) = best?;
    let sz = target_size.clamp(64, 256);
    let mut pixels = decode_bytes_scaled_rgba(png, sz, sz)?;
    premultiply_rgba(&mut pixels);
    Some(ExtractedIconRgba {
        width: sz,
        height: sz,
        pixels_rgba: pixels,
    })
}

unsafe fn read_resource_bytes<'a>(
    hmod: windows::Win32::Foundation::HMODULE,
    hrsrc: windows::Win32::Foundation::HRSRC,
) -> Option<&'a [u8]> {
    unsafe {
        let size = SizeofResource(hmod, hrsrc) as usize;
        if size == 0 {
            return None;
        }
        let loaded = LoadResource(hmod, hrsrc).ok()?;
        let ptr = LockResource(loaded);
        if ptr.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(ptr.cast::<u8>(), size))
    }
}

pub(super) fn premultiply_rgba(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(px[3]);
        px[0] = ((u16::from(px[0]) * a + 127) / 255) as u8;
        px[1] = ((u16::from(px[1]) * a + 127) / 255) as u8;
        px[2] = ((u16::from(px[2]) * a + 127) / 255) as u8;
    }
}
