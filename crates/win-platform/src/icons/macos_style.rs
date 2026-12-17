use std::path::Path;

use crate::icons::ExtractedIconRgba;

#[must_use]
pub fn polish_macos_icon(
    exe_path: &str,
    extracted: Option<ExtractedIconRgba>,
    size: u32,
) -> Option<ExtractedIconRgba> {
    let sz = size.clamp(64, 256);
    let stem = Path::new(exe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();

    match stem.as_str() {
        "explorer" => Some(render_finder_squircle(sz)),
        "windowsterminal" | "wt" | "cmd" | "powershell" | "pwsh" => {
            Some(render_terminal_squircle(sz))
        }
        _ => extracted.map(apply_subtle_gloss),
    }
}

fn squircle_mask(nx: f32, ny: f32, radius: f32) -> f32 {
    let p = 4.6_f32;
    let d = (nx.abs().powf(p) + ny.abs().powf(p)).powf(1.0 / p);
    ((radius - d) * 32.0 + 0.5).clamp(0.0, 1.0)
}

fn premul_pixel(r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    let aa = a.clamp(0.0, 1.0);
    [
        (r.clamp(0.0, 1.0) * aa * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * aa * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * aa * 255.0).round() as u8,
        (aa * 255.0).round() as u8,
    ]
}

fn render_finder_squircle(size: u32) -> ExtractedIconRgba {
    let mut pixels = vec![0_u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let nx = ((x as f32 + 0.5) / size as f32) * 2.0 - 1.0;
            let ny = ((y as f32 + 0.5) / size as f32) * 2.0 - 1.0;
            let alpha = squircle_mask(nx, ny, 0.88);
            if alpha <= 0.004 {
                continue;
            }
            let split_x = 0.04 * (1.0 - (ny * 1.1).powi(2)).max(0.0) - ny * 0.05;
            let is_left = nx < split_x;
            let grad = (1.0 - ny) * 0.5;
            let (mut r, mut g, mut b) = if is_left {
                (0.14 + 0.14 * grad, 0.56 + 0.24 * grad, 0.98)
            } else {
                (0.76 + 0.18 * grad, 0.88 + 0.10 * grad, 0.99)
            };
            let eye_l = ((nx + 0.28).powi(2) + (ny + 0.14).powi(2) * 0.5).sqrt();
            let eye_r = ((nx - 0.30).powi(2) + (ny + 0.14).powi(2) * 0.5).sqrt();
            let smile_r = ((nx).powi(2) + (ny - 0.08).powi(2)).sqrt();
            let smile = ny > 0.10 && (smile_r - 0.42).abs() < 0.036 && nx.abs() < 0.40;
            let edge = (nx - split_x).abs() < 0.025 && ny.abs() < 0.72;
            if eye_l < 0.055 || eye_r < 0.055 || smile || edge {
                (r, g, b) = (0.08, 0.16, 0.34);
            }
            let sheen = ((0.5 - ny) * 0.22).max(0.0);
            let px = premul_pixel(r + sheen, g + sheen, b + sheen, alpha);
            let off = ((y * size + x) * 4) as usize;
            pixels[off..off + 4].copy_from_slice(&px);
        }
    }
    ExtractedIconRgba {
        width: size,
        height: size,
        pixels_rgba: pixels,
    }
}

fn render_terminal_squircle(size: u32) -> ExtractedIconRgba {
    let mut pixels = vec![0_u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let nx = ((x as f32 + 0.5) / size as f32) * 2.0 - 1.0;
            let ny = ((y as f32 + 0.5) / size as f32) * 2.0 - 1.0;
            let outer = squircle_mask(nx, ny, 0.88);
            if outer <= 0.004 {
                continue;
            }
            let inner = squircle_mask(nx, ny, 0.79);
            let grad = (1.0 - ny) * 0.5;
            let (mut r, mut g, mut b) = if inner > 0.5 {
                (0.07 + 0.04 * grad, 0.08 + 0.04 * grad, 0.11 + 0.05 * grad)
            } else {
                (0.68 + 0.18 * grad, 0.72 + 0.18 * grad, 0.78 + 0.16 * grad)
            };
            let gt_top = ((ny + 0.26) - (nx + 0.36) * 0.85).abs() < 0.048
                && (-0.38..=-0.16).contains(&nx)
                && ny <= -0.05;
            let gt_bot = ((ny + 0.04) + (nx + 0.36) * 0.85).abs() < 0.048
                && (-0.38..=-0.16).contains(&nx)
                && ny >= -0.09;
            let under = (ny - 0.10).abs() < 0.036 && (-0.08..=0.22).contains(&nx);
            if gt_top || gt_bot || under {
                (r, g, b) = (0.94, 0.97, 1.0);
            }
            let px = premul_pixel(r, g, b, outer);
            let off = ((y * size + x) * 4) as usize;
            pixels[off..off + 4].copy_from_slice(&px);
        }
    }
    ExtractedIconRgba {
        width: size,
        height: size,
        pixels_rgba: pixels,
    }
}

fn apply_subtle_gloss(mut icon: ExtractedIconRgba) -> ExtractedIconRgba {
    let w = icon.width.max(1);
    let h = icon.height.max(1);
    for y in 0..h {
        let ny = (y as f32 + 0.5) / h as f32;
        if ny > 0.42 {
            break;
        }
        let boost = (0.42 - ny) * 0.14;
        for x in 0..w {
            let off = ((y * w + x) * 4) as usize;
            let a = icon.pixels_rgba[off + 3] as f32 / 255.0;
            if a > 0.1 {
                for c in 0..3 {
                    let v = icon.pixels_rgba[off + c] as f32 + boost * 255.0 * a;
                    icon.pixels_rgba[off + c] = v.clamp(0.0, 255.0).round() as u8;
                }
            }
        }
    }
    icon
}
