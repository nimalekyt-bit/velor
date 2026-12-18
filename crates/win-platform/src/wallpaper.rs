use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::w;

#[derive(Debug, Clone, Copy)]
pub struct WallpaperPresetInfo {
    pub id: &'static str,
    pub locale_key: &'static str,
    pub top_rgb: [f32; 3],
    pub mid_rgb: [f32; 3],
    pub bot_rgb: [f32; 3],
    pub accent_rgb: [f32; 3],
}

pub const WALLPAPER_PRESETS: &[WallpaperPresetInfo] = &[
    WallpaperPresetInfo {
        id: "sequoia_sunrise",
        locale_key: "wallpaper-sequoia-sunrise",
        top_rgb: [0.05, 0.12, 0.28],
        mid_rgb: [0.16, 0.45, 0.64],
        bot_rgb: [0.94, 0.56, 0.34],
        accent_rgb: [0.42, 0.84, 0.90],
    },
    WallpaperPresetInfo {
        id: "sequoia_midnight",
        locale_key: "wallpaper-sequoia-midnight",
        top_rgb: [0.02, 0.05, 0.15],
        mid_rgb: [0.07, 0.22, 0.48],
        bot_rgb: [0.18, 0.48, 0.74],
        accent_rgb: [0.44, 0.78, 1.00],
    },
    WallpaperPresetInfo {
        id: "sonoma_horizon",
        locale_key: "wallpaper-sonoma-horizon",
        top_rgb: [0.04, 0.14, 0.24],
        mid_rgb: [0.10, 0.46, 0.54],
        bot_rgb: [0.28, 0.74, 0.58],
        accent_rgb: [0.54, 0.92, 0.76],
    },
    WallpaperPresetInfo {
        id: "ventura_wave",
        locale_key: "wallpaper-ventura-wave",
        top_rgb: [0.06, 0.10, 0.32],
        mid_rgb: [0.34, 0.26, 0.68],
        bot_rgb: [0.96, 0.48, 0.30],
        accent_rgb: [1.00, 0.72, 0.36],
    },
    WallpaperPresetInfo {
        id: "monterey_prism",
        locale_key: "wallpaper-monterey-prism",
        top_rgb: [0.08, 0.04, 0.22],
        mid_rgb: [0.46, 0.14, 0.62],
        bot_rgb: [0.88, 0.28, 0.68],
        accent_rgb: [0.74, 0.52, 1.00],
    },
    WallpaperPresetInfo {
        id: "obsidian_glass",
        locale_key: "wallpaper-obsidian-glass",
        top_rgb: [0.02, 0.03, 0.06],
        mid_rgb: [0.07, 0.12, 0.22],
        bot_rgb: [0.12, 0.22, 0.38],
        accent_rgb: [0.48, 0.70, 0.98],
    },
];

#[must_use]
pub fn find_preset(id: &str) -> Option<&'static WallpaperPresetInfo> {
    WALLPAPER_PRESETS.iter().find(|p| p.id == id)
}

#[must_use]
pub fn pick_custom_wallpaper_file() -> Option<PathBuf> {
    // SAFETY: Standard Shell FileOpenDialog on apartment-initialized thread, freeing CoTaskMem path.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let filter = [COMDLG_FILTERSPEC {
            pszName: w!("Images (*.png;*.jpg;*.jpeg;*.bmp;*.webp)"),
            pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.webp"),
        }];
        let _ = dialog.SetFileTypes(&filter);
        let _ = dialog.SetOptions(FOS_FILEMUSTEXIST);
        if dialog.Show(None).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path_str = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0.cast()));
        path_str.map(PathBuf::from)
    }
}

#[must_use]
pub fn query_current_wallpaper() -> Option<String> {
    let mut buf = [0_u16; 260];
    // SAFETY: Standard SystemParametersInfoW(SPI_GETDESKWALLPAPER) into fixed UTF-16 buffer.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    if !ok {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path = String::from_utf16_lossy(&buf[..len]).trim().to_owned();
    (!path.is_empty()).then_some(path)
}

#[must_use]
pub fn resolve_bundled_wallpaper(preset_id: &str) -> Option<PathBuf> {
    let rel = format!("assets/wallpapers/{preset_id}.jpg");
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        roots.push(dir.to_path_buf());
        if let Some(p1) = dir.parent().and_then(|p| p.parent()) {
            roots.push(p1.to_path_buf());
        }
    }
    for root in roots {
        let cand = root.join(&rel);
        if cand.is_file() {
            return std::fs::canonicalize(cand).ok();
        }
    }
    None
}

pub fn apply_wallpaper_path(path: &Path) -> Result<(), String> {
    let mut wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().collect();
    wide.push(0);
    // SAFETY: Null-terminated UTF-16 path passed to SystemParametersInfoW(SPI_SETDESKWALLPAPER).
    let res = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr().cast_mut().cast()),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| format!("SPI_SETDESKWALLPAPER failed: {e}"))
    };
    if res.is_ok() {
        crate::image_decode::invalidate_wallpaper_cache();
    }
    res
}

pub fn generate_and_apply_preset(
    preset_id: &str,
    cache_dir: &Path,
    width: u32,
    height: u32,
) -> Result<PathBuf, String> {
    let preset =
        find_preset(preset_id).ok_or_else(|| format!("unknown wallpaper preset: {preset_id}"))?;
    if let Some(bundled) = resolve_bundled_wallpaper(preset_id) {
        apply_wallpaper_path(&bundled)?;
        return Ok(bundled);
    }
    let w = width.clamp(1280, 2560);
    let h = height.clamp(720, 1440);
    std::fs::create_dir_all(cache_dir).map_err(|e| e.to_string())?;
    let out_path = cache_dir.join(format!("{preset_id}_v2_{w}x{h}.bmp"));
    let expected_size = expected_bmp_bytes(w, h);
    let cached_ok = std::fs::metadata(&out_path).is_ok_and(|m| m.len() == expected_size as u64);
    if !cached_ok {
        render_preset_bmp(preset, &out_path, w, h)?;
    }
    apply_wallpaper_path(&out_path)?;
    Ok(out_path)
}

fn expected_bmp_bytes(w: u32, h: u32) -> usize {
    let stride = (w as usize * 3).div_ceil(4) * 4;
    54 + stride * h as usize
}

pub fn render_preset_bmp(
    preset: &WallpaperPresetInfo,
    out_path: &Path,
    w: u32,
    h: u32,
) -> Result<(), String> {
    let stride = (w as usize * 3).div_ceil(4) * 4;
    let img_bytes = stride * h as usize;
    let file_size = 54_u32.saturating_add(img_bytes as u32);
    let file = File::create(out_path).map_err(|e| e.to_string())?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    write_bmp_header(&mut writer, w, h, file_size, img_bytes as u32)?;

    let mut row = vec![0_u8; stride];
    let inv_w = 1.0 / (w.max(1) as f32);
    let inv_h = 1.0 / (h.max(1) as f32);
    for y in 0..h {
        let v = y as f32 * inv_h;
        for x in 0..w {
            let u = x as f32 * inv_w;
            let rgb = sample_sculpted_macos(preset, u, v, x, y);
            let off = x as usize * 3;
            row[off] = rgb[2];
            row[off + 1] = rgb[1];
            row[off + 2] = rgb[0];
        }
        writer.write_all(&row).map_err(|e| e.to_string())?;
    }
    writer.flush().map_err(|e| e.to_string())
}

fn write_bmp_header(
    writer: &mut BufWriter<File>,
    w: u32,
    h: u32,
    file_size: u32,
    img_bytes: u32,
) -> Result<(), String> {
    let mut hdr = [0_u8; 54];
    hdr[0..2].copy_from_slice(b"BM");
    hdr[2..6].copy_from_slice(&file_size.to_le_bytes());
    hdr[10..14].copy_from_slice(&54_u32.to_le_bytes());
    hdr[14..18].copy_from_slice(&40_u32.to_le_bytes());
    hdr[18..22].copy_from_slice(&(w as i32).to_le_bytes());
    hdr[22..26].copy_from_slice(&(-(h as i32)).to_le_bytes());
    hdr[26..28].copy_from_slice(&1_u16.to_le_bytes());
    hdr[28..30].copy_from_slice(&24_u16.to_le_bytes());
    hdr[34..38].copy_from_slice(&img_bytes.to_le_bytes());
    writer.write_all(&hdr).map_err(|e| e.to_string())
}

fn sample_sculpted_macos(preset: &WallpaperPresetInfo, u: f32, v: f32, x: u32, y: u32) -> [u8; 3] {
    let mut col = lerp_rgb(preset.top_rgb, preset.mid_rgb, smooth((v * 1.15).min(1.0)));
    let dx = u - 0.62;
    let dy = v - 0.28;
    let sky_glow = (-(dx * dx * 2.4 + dy * dy * 4.2)).exp() * 0.42;
    col = lerp_rgb(col, preset.accent_rgb, sky_glow);

    // 6 overlapping sculptural macOS silk-petal folds with soft drop shadow & rim crest.
    for k in 0..6 {
        let kf = k as f32;
        let p = (kf + 1.0) / 6.0;
        let arch = 0.08 * ((u * 2.6 + kf * 0.92).sin()) + 0.045 * ((u * 5.2 - kf * 1.3).cos());
        let tilt = (u - 0.5) * (0.28 - kf * 0.085);
        let ridge_y = 0.22 + kf * 0.115 + arch + tilt;
        let dist = v - ridge_y;

        if dist < 0.0 {
            let shadow = (-dist.abs() * (14.0 - kf * 0.8)).exp() * 0.28;
            col = lerp_rgb(col, [0.01, 0.02, 0.05], shadow);
        }
        let mask = smooth(((dist + 0.004) / 0.008).clamp(0.0, 1.0));
        if mask > 0.001 {
            let depth = (dist / 0.36).clamp(0.0, 1.0);
            let tone_top = lerp_rgb(preset.mid_rgb, preset.accent_rgb, 0.32 + p * 0.42);
            let tone_bot = lerp_rgb(preset.top_rgb, preset.bot_rgb, p * 0.92);
            let fold_rgb = lerp_rgb(tone_top, tone_bot, smooth(depth));
            let crest = (-(dist / 0.022).powi(2)).exp() * (0.16 + 0.10 * p);
            let lit = [
                (fold_rgb[0] + preset.accent_rgb[0] * crest).clamp(0.0, 1.0),
                (fold_rgb[1] + preset.accent_rgb[1] * crest).clamp(0.0, 1.0),
                (fold_rgb[2] + preset.accent_rgb[2] * crest).clamp(0.0, 1.0),
            ];
            col = lerp_rgb(col, lit, mask);
        }
    }

    let hash = ((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) & 0xFF) as f32;
    let grain = (hash / 255.0 - 0.5) * (1.8 / 255.0);
    [
        ((col[0] + grain).clamp(0.0, 1.0) * 255.0) as u8,
        ((col[1] + grain).clamp(0.0, 1.0) * 255.0) as u8,
        ((col[2] + grain).clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn smooth(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_bmp_with_expected_size() {
        let dir = std::env::temp_dir().join("velor_wallpaper_test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test_sequoia.bmp");
        let preset = &WALLPAPER_PRESETS[0];
        render_preset_bmp(preset, &path, 64, 36).expect("bmp render ok");
        let bytes = std::fs::read(&path).expect("read bmp");
        assert_eq!(&bytes[0..2], b"BM");
        assert_eq!(bytes.len(), expected_bmp_bytes(64, 36));
        assert!(bytes[54..].iter().any(|&b| b > 10));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
