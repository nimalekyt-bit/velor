use std::path::Path;

use crate::icons::ExtractedIconRgba;

#[must_use]
pub fn polish_macos_icon(
    exe_path: &str,
    extracted: Option<ExtractedIconRgba>,
    size: u32,
) -> Option<ExtractedIconRgba> {
    let sz = size.clamp(64, 256);
    if exe_path == "velor:recycle_bin_empty" {
        return Some(render_supersampled(sz, |nx, ny| {
            recycle_bin_sample(nx, ny, false)
        }));
    }
    if exe_path == "velor:recycle_bin_full" {
        return Some(render_supersampled(sz, |nx, ny| {
            recycle_bin_sample(nx, ny, true)
        }));
    }
    let stem = Path::new(exe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();

    match stem.as_str() {
        "explorer" => Some(render_supersampled(sz, finder_sample)),
        "windowsterminal" | "wt" | "cmd" | "powershell" | "pwsh" => {
            Some(render_supersampled(sz, terminal_sample))
        }
        _ => extracted.map(apply_subtle_gloss),
    }
}

fn render_supersampled<F>(size: u32, sample: F) -> ExtractedIconRgba
where
    F: Fn(f32, f32) -> [f32; 4],
{
    let mut pixels = vec![0_u8; (size * size * 4) as usize];
    let inv = 2.0 / size as f32;
    const SUB: [f32; 3] = [0.166_667, 0.5, 0.833_333];

    for y in 0..size {
        for x in 0..size {
            let mut acc = [0.0_f32; 4];
            for sy in SUB {
                let ny = (y as f32 + sy) * inv - 1.0;
                for sx in SUB {
                    let nx = (x as f32 + sx) * inv - 1.0;
                    let c = sample(nx, ny);
                    let a = c[3].clamp(0.0, 1.0);
                    acc[0] += c[0].clamp(0.0, 1.0) * a;
                    acc[1] += c[1].clamp(0.0, 1.0) * a;
                    acc[2] += c[2].clamp(0.0, 1.0) * a;
                    acc[3] += a;
                }
            }
            let n = 9.0_f32;
            let i = ((y * size + x) * 4) as usize;
            pixels[i] = ((acc[0] / n) * 255.0).round() as u8;
            pixels[i + 1] = ((acc[1] / n) * 255.0).round() as u8;
            pixels[i + 2] = ((acc[2] / n) * 255.0).round() as u8;
            pixels[i + 3] = ((acc[3] / n) * 255.0).round() as u8;
        }
    }
    ExtractedIconRgba {
        width: size,
        height: size,
        pixels_rgba: pixels,
    }
}

fn squircle_sdf(nx: f32, ny: f32, radius: f32) -> f32 {
    let p = 4.6_f32;
    (nx.abs().powf(p) + ny.abs().powf(p)).powf(1.0 / p) - radius
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let k = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
    ((pax - bax * h).powi(2) + (pay - bay * h).powi(2)).sqrt()
}

fn finder_sample(nx: f32, ny: f32) -> [f32; 4] {
    let body_d = squircle_sdf(nx, ny, 0.88);
    let outer_a = smoothstep(0.014, -0.014, body_d);
    if outer_a <= 0.001 {
        return [0.0; 4];
    }

    let t = ((ny + 0.88) / 1.76).clamp(0.0, 1.0);
    let seam_x = 0.02 + 0.11 * (-((ny - 0.02) / 0.28).powi(2)).exp() - 0.08 * ny;
    let side = smoothstep(seam_x - 0.014, seam_x + 0.014, nx);

    let blue = mix3([0.27, 0.81, 1.00], [0.07, 0.45, 0.96], t);
    let silver = mix3([0.97, 0.98, 1.00], [0.80, 0.87, 0.96], t);
    let mut rgb = mix3(blue, silver, side);

    if nx > seam_x {
        let crease = (-((nx - seam_x) * 14.0).abs()).exp() * 0.22;
        rgb = mix3(rgb, [0.06, 0.15, 0.34], crease);
    }

    let eye_l = sd_segment(nx, ny, -0.35, -0.25, -0.35, -0.10) - 0.050;
    let eye_r = sd_segment(nx, ny, 0.35, -0.25, 0.35, -0.10) - 0.050;
    let eyes = smoothstep(0.012, -0.012, eye_l.min(eye_r));

    let smile_cy = -0.06_f32;
    let smile_r = 0.43_f32;
    let d_arc = if ny >= 0.12 {
        (((nx * nx + (ny - smile_cy).powi(2)).sqrt()) - smile_r).abs()
    } else {
        let ex = (smile_r * smile_r - (0.12 - smile_cy).powi(2)).sqrt();
        ((nx.abs() - ex).powi(2) + (ny - 0.12).powi(2)).sqrt()
    };
    let smile = smoothstep(0.044, 0.022, d_arc);
    rgb = mix3(rgb, [0.09, 0.18, 0.33], eyes.max(smile) * 0.94);

    let sheen = (1.0 - smoothstep(-0.88, -0.10, ny)) * 0.13;
    let rim = smoothstep(-0.04, 0.0, body_d) * 0.20;
    rgb = mix3(rgb, [1.0, 1.0, 1.0], (sheen + rim).min(0.32));
    [rgb[0], rgb[1], rgb[2], outer_a]
}

fn terminal_sample(nx: f32, ny: f32) -> [f32; 4] {
    let outer_d = squircle_sdf(nx, ny, 0.88);
    let outer_a = smoothstep(0.014, -0.014, outer_d);
    if outer_a <= 0.001 {
        return [0.0; 4];
    }

    let t = ((ny + 0.88) / 1.76).clamp(0.0, 1.0);
    let frame_rgb = mix3([0.92, 0.94, 0.97], [0.64, 0.68, 0.74], t);
    let bezel_edge = smoothstep(-0.035, 0.0, outer_d) * 0.24;
    let mut rgb = mix3(frame_rgb, [0.36, 0.39, 0.45], bezel_edge);

    let inner_d = squircle_sdf(nx, ny, 0.76);
    let inner_mask = smoothstep(0.014, -0.014, inner_d);
    let screen = mix3([0.14, 0.16, 0.20], [0.06, 0.07, 0.09], t);
    let inner_rim = smoothstep(-0.03, 0.0, inner_d) * 0.35;
    let screen_shaded = mix3(screen, [0.02, 0.02, 0.03], inner_rim);
    rgb = mix3(rgb, screen_shaded, inner_mask);

    let gloss = ((0.35 - (nx + ny) * 0.45).clamp(0.0, 1.0)) * 0.07 * inner_mask;
    rgb = mix3(rgb, [1.0, 1.0, 1.0], gloss);

    let d_top = sd_segment(nx, ny, -0.45, -0.27, -0.17, -0.08);
    let d_bot = sd_segment(nx, ny, -0.17, -0.08, -0.45, 0.11);
    let d_bar = sd_segment(nx, ny, -0.06, 0.15, 0.24, 0.15);
    let d_glyph = d_top.min(d_bot).min(d_bar);

    let shadow_d = sd_segment(nx, ny - 0.03, -0.45, -0.27, -0.17, -0.08)
        .min(sd_segment(nx, ny - 0.03, -0.17, -0.08, -0.45, 0.11))
        .min(sd_segment(nx, ny - 0.03, -0.06, 0.15, 0.24, 0.15));
    let glyph_shadow = smoothstep(0.075, 0.035, shadow_d) * 0.45;
    let glyph_fill = smoothstep(0.056, 0.036, d_glyph);

    rgb = mix3(rgb, [0.0, 0.0, 0.0], glyph_shadow);
    rgb = mix3(rgb, [0.95, 0.96, 0.98], glyph_fill);
    [rgb[0], rgb[1], rgb[2], outer_a]
}

fn recycle_bin_sample(nx: f32, ny: f32, full: bool) -> [f32; 4] {
    let top_y = -0.52_f32;
    let bot_y = 0.74_f32;
    let vt = ((ny - top_y) / (bot_y - top_y)).clamp(0.0, 1.0);
    let half_w = 0.56 - vt * 0.15;

    let rim_d = ((nx / 0.56).powi(2) + ((ny - top_y) / 0.13).powi(2)).sqrt() - 1.0;
    let rim_ring = (rim_d * 0.35).abs() - 0.022;

    let mut rgb = [0.0_f32; 3];
    let mut alpha = 0.0_f32;

    if full && ny > -0.78 && ny < top_y + 0.06 && nx.abs() < 0.46 {
        let p1 = ((nx + 0.16) / 0.22).powi(2) + ((ny + 0.54) / 0.19).powi(2);
        let p2 = ((nx - 0.15) / 0.24).powi(2) + ((ny + 0.52) / 0.21).powi(2);
        let paper_mask = smoothstep(1.06, 0.88, p1.min(p2));
        if paper_mask > 0.001 {
            let shade = 0.88 + 0.12 * (nx * 9.0 + ny * 7.0).sin();
            rgb = [0.95 * shade, 0.97 * shade, 1.0];
            alpha = paper_mask;
        }
    }

    if ny >= top_y && ny <= bot_y + 0.07 {
        let bot_arc = ((nx / 0.41).powi(2) + ((ny - bot_y) / 0.065).powi(2)).sqrt();
        let in_body = (nx.abs() <= half_w) && (ny <= bot_y || bot_arc <= 1.0);
        if in_body {
            let edge_a = smoothstep(half_w + 0.025, half_w - 0.02, nx.abs());
            let spec = (1.0 - ((nx + 0.24) * 3.0).abs()).clamp(0.0, 1.0) * 0.30;
            let gx = (nx * 24.0 + ny * 18.0).sin();
            let gy = (nx * 24.0 - ny * 18.0).sin();
            let mesh = ((gx * gy).abs() > 0.55) as i32 as f32 * 0.12;
            let body_col = mix3([0.52, 0.59, 0.69], [0.85, 0.90, 0.96], spec + mesh);
            let body_a = (0.76 * edge_a).max(0.0);
            rgb = mix3(rgb, body_col, body_a);
            alpha = alpha.max(body_a);
        }
    }

    let rim_a = smoothstep(0.015, -0.015, rim_ring);
    if rim_a > 0.001 {
        let rim_col = mix3(
            [0.92, 0.95, 0.99],
            [0.60, 0.67, 0.77],
            (ny - top_y + 0.13) / 0.26,
        );
        rgb = mix3(rgb, rim_col, rim_a);
        alpha = alpha.max(rim_a);
    }

    [rgb[0], rgb[1], rgb[2], alpha]
}

fn apply_subtle_gloss(mut icon: ExtractedIconRgba) -> ExtractedIconRgba {
    let w = icon.width as usize;
    let h = icon.height as usize;
    for y in 0..h {
        let ny = y as f32 / h.max(1) as f32;
        if ny > 0.45 {
            break;
        }
        let gloss = ((0.45 - ny) / 0.45) * 14.0;
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let a = icon.pixels_rgba[idx + 3] as f32 / 255.0;
            if a > 0.12 {
                for c in 0..3 {
                    let v = icon.pixels_rgba[idx + c] as f32 + gloss * a;
                    icon.pixels_rgba[idx + c] = v.clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    icon
}
