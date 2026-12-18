use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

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
        top_rgb: [0.06, 0.14, 0.30],
        mid_rgb: [0.16, 0.44, 0.62],
        bot_rgb: [0.92, 0.56, 0.34],
        accent_rgb: [0.34, 0.78, 0.86],
    },
    WallpaperPresetInfo {
        id: "sequoia_midnight",
        locale_key: "wallpaper-sequoia-midnight",
        top_rgb: [0.03, 0.06, 0.16],
        mid_rgb: [0.08, 0.22, 0.46],
        bot_rgb: [0.18, 0.46, 0.68],
        accent_rgb: [0.36, 0.72, 1.00],
    },
    WallpaperPresetInfo {
        id: "sonoma_horizon",
        locale_key: "wallpaper-sonoma-horizon",
        top_rgb: [0.05, 0.16, 0.26],
        mid_rgb: [0.12, 0.48, 0.52],
        bot_rgb: [0.28, 0.72, 0.58],
        accent_rgb: [0.46, 0.90, 0.74],
    },
    WallpaperPresetInfo {
        id: "ventura_wave",
        locale_key: "wallpaper-ventura-wave",
        top_rgb: [0.07, 0.11, 0.32],
        mid_rgb: [0.32, 0.28, 0.68],
        bot_rgb: [0.94, 0.48, 0.32],
        accent_rgb: [1.00, 0.68, 0.34],
    },
    WallpaperPresetInfo {
        id: "monterey_prism",
        locale_key: "wallpaper-monterey-prism",
        top_rgb: [0.10, 0.05, 0.24],
        mid_rgb: [0.44, 0.14, 0.58],
        bot_rgb: [0.84, 0.28, 0.66],
        accent_rgb: [0.68, 0.48, 1.00],
    },
    WallpaperPresetInfo {
        id: "obsidian_glass",
        locale_key: "wallpaper-obsidian-glass",
        top_rgb: [0.02, 0.03, 0.06],
        mid_rgb: [0.06, 0.10, 0.18],
        bot_rgb: [0.10, 0.18, 0.30],
        accent_rgb: [0.40, 0.62, 0.94],
    },
];

#[must_use]
pub fn find_preset(id: &str) -> Option<&'static WallpaperPresetInfo> {
    WALLPAPER_PRESETS.iter().find(|p| p.id == id)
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

pub fn apply_wallpaper_path(path: &Path) -> Result<(), String> {
    let mut wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().collect();
    wide.push(0);
    // SAFETY: Null-terminated UTF-16 path passed to SystemParametersInfoW(SPI_SETDESKWALLPAPER).
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr().cast_mut().cast()),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| format!("SPI_SETDESKWALLPAPER failed: {e}"))
    }
}

pub fn generate_and_apply_preset(
    preset_id: &str,
    cache_dir: &Path,
    width: u32,
    height: u32,
) -> Result<PathBuf, String> {
    let preset =
        find_preset(preset_id).ok_or_else(|| format!("unknown wallpaper preset: {preset_id}"))?;
    let w = width.clamp(1280, 2560);
    let h = height.clamp(720, 1440);
    std::fs::create_dir_all(cache_dir).map_err(|e| e.to_string())?;
    let out_path = cache_dir.join(format!("{preset_id}_{w}x{h}.bmp"));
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
            let rgb = sample_macos_ribbon(preset, u, v, x, y);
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

fn sample_macos_ribbon(preset: &WallpaperPresetInfo, u: f32, v: f32, x: u32, y: u32) -> [u8; 3] {
    let base_t = (v * 0.85 + u * 0.25).clamp(0.0, 1.0);
    let mut col = if base_t < 0.52 {
        lerp_rgb(preset.top_rgb, preset.mid_rgb, smooth(base_t / 0.52))
    } else {
        lerp_rgb(
            preset.mid_rgb,
            preset.bot_rgb,
            smooth((base_t - 0.52) / 0.48),
        )
    };

    // Layered smooth silk ribbons reminiscent of macOS Sequoia/Sonoma waves.
    let wave1 = 0.46 + 0.16 * (u * 3.8 + 0.4).sin() + 0.08 * (u * 7.2 - 0.8).cos();
    let band1 = (-(v - wave1).powi(2) * 32.0).exp();
    let ridge1 = smooth(1.0 - ((v - wave1).abs() * 11.0).clamp(0.0, 1.0)) * 0.42;

    let wave2 = 0.62 + 0.14 * (u * 3.1 + 2.1).sin() + 0.06 * (u * 5.6 + 0.5).cos();
    let band2 = (-(v - wave2).powi(2) * 24.0).exp();

    let dx = u - 0.55;
    let dy = v - 0.36;
    let glow = (-(dx * dx * 3.2 + dy * dy * 4.5)).exp() * 0.30;

    col = lerp_rgb(col, preset.accent_rgb, (band1 * 0.48 + glow).min(0.85));
    col = lerp_rgb(col, preset.bot_rgb, (band2 * 0.42).min(0.75));
    for c in &mut col {
        *c = (*c + ridge1 * 0.22).clamp(0.0, 1.0);
    }

    // Subtle spatial dither (+/- 0.5 LSB) eliminates 8-bit gradient banding.
    let hash = ((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) & 0xFF) as f32;
    let dither = (hash / 255.0 - 0.5) * (1.2 / 255.0);
    [
        ((col[0] + dither).clamp(0.0, 1.0) * 255.0) as u8,
        ((col[1] + dither).clamp(0.0, 1.0) * 255.0) as u8,
        ((col[2] + dither).clamp(0.0, 1.0) * 255.0) as u8,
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
