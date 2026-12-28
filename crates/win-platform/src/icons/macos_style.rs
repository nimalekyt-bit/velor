use std::path::Path;

use crate::icons::ExtractedIconRgba;

#[must_use]
pub fn polish_macos_icon(
    exe_path: &str,
    extracted: Option<ExtractedIconRgba>,
    size: u32,
) -> Option<ExtractedIconRgba> {
    polish_macos_icon_styled(exe_path, extracted, size, false)
}

#[must_use]
pub fn polish_macos_icon_styled(
    exe_path: &str,
    extracted: Option<ExtractedIconRgba>,
    size: u32,
    uniform_squircle: bool,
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
    if exe_path == "velor:stack_downloads" {
        return Some(render_supersampled(sz, downloads_folder_sample));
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
        _ => Some(
            extracted
                .map(|raw| trim_transparent_padding(raw, sz, uniform_squircle))
                .unwrap_or_else(|| render_supersampled(sz, generic_app_sample)),
        ),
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

fn sd_rot_box(p: [f32; 2], center: [f32; 2], ang: f32, half: [f32; 2], r: f32) -> f32 {
    let dx = p[0] - center[0];
    let dy = p[1] - center[1];
    let (s, c) = ang.sin_cos();
    let rx = (dx * c + dy * s).abs() - half[0];
    let ry = (-dx * s + dy * c).abs() - half[1];
    let ox = rx.max(0.0);
    let oy = ry.max(0.0);
    (ox * ox + oy * oy).sqrt() + rx.max(ry).min(0.0) - r
}

fn generic_app_sample(nx: f32, ny: f32) -> [f32; 4] {
    let body_d = squircle_sdf(nx, ny, 0.88);
    let outer_a = smoothstep(0.015, -0.015, body_d);
    if outer_a <= 0.001 {
        return [0.0; 4];
    }
    let t = ((ny + 0.88) / 1.76).clamp(0.0, 1.0);
    let mut rgb = mix3([0.28, 0.52, 0.94], [0.14, 0.22, 0.44], t);
    let ring = smoothstep(0.03, 0.0, ((nx * nx + ny * ny).sqrt() - 0.36).abs());
    let dot = smoothstep(0.14, 0.10, (nx * nx + ny * ny).sqrt());
    rgb = mix3(rgb, [0.95, 0.98, 1.0], (ring * 0.65 + dot * 0.85).min(0.92));
    [rgb[0], rgb[1], rgb[2], outer_a]
}

fn finder_sample(nx: f32, ny: f32) -> [f32; 4] {
    let body_d = squircle_sdf(nx, ny, 0.88);
    let outer_a = smoothstep(0.014, -0.014, body_d);
    if outer_a <= 0.001 {
        return [0.0; 4];
    }

    let t = ((ny + 0.88) / 1.76).clamp(0.0, 1.0);
    let seam_x = 0.01 + 0.095 * (-((ny + 0.02) / 0.30).powi(2)).exp() - 0.065 * ny;
    let side = smoothstep(seam_x - 0.012, seam_x + 0.012, nx);

    let blue = mix3([0.24, 0.78, 1.00], [0.06, 0.44, 0.96], t);
    let silver = mix3([0.97, 0.98, 1.00], [0.83, 0.89, 0.97], t);
    let mut rgb = mix3(blue, silver, side);

    if nx > seam_x {
        let crease = (-((nx - seam_x) * 16.0).abs()).exp() * 0.16;
        rgb = mix3(rgb, [0.06, 0.15, 0.34], crease);
    }

    let eye_l = sd_segment(nx, ny, -0.34, -0.23, -0.34, -0.11) - 0.042;
    let eye_r = sd_segment(nx, ny, 0.34, -0.23, 0.34, -0.11) - 0.042;
    let eyes = smoothstep(0.011, -0.011, eye_l.min(eye_r));

    let smile_cy = -0.05_f32;
    let smile_r = 0.41_f32;
    let d_arc = if ny >= 0.12 {
        (((nx * nx + (ny - smile_cy).powi(2)).sqrt()) - smile_r).abs()
    } else {
        let ex = (smile_r * smile_r - (0.12 - smile_cy).powi(2)).sqrt();
        ((nx.abs() - ex).powi(2) + (ny - 0.12).powi(2)).sqrt()
    };
    let smile = smoothstep(0.036, 0.016, d_arc);
    rgb = mix3(rgb, [0.10, 0.18, 0.32], eyes.max(smile) * 0.92);

    let sheen = (1.0 - smoothstep(-0.88, -0.15, ny)) * 0.10;
    let rim = smoothstep(-0.025, 0.0, body_d) * 0.12;
    rgb = mix3(rgb, [1.0, 1.0, 1.0], (sheen + rim).min(0.22));
    [rgb[0], rgb[1], rgb[2], outer_a]
}

fn terminal_sample(nx: f32, ny: f32) -> [f32; 4] {
    let outer_d = squircle_sdf(nx, ny, 0.88);
    let outer_a = smoothstep(0.014, -0.014, outer_d);
    if outer_a <= 0.001 {
        return [0.0; 4];
    }

    // Sleek dark titanium macOS Terminal bezel without harsh white halo.
    let t = ((ny + 0.88) / 1.76).clamp(0.0, 1.0);
    let frame_rgb = mix3([0.34, 0.37, 0.43], [0.16, 0.18, 0.22], t);
    let top_rim = smoothstep(-0.025, 0.0, outer_d) * ((0.5 - ny * 0.5).clamp(0.0, 1.0)) * 0.18;
    let mut rgb = mix3(frame_rgb, [0.68, 0.72, 0.80], top_rim);

    let inner_d = squircle_sdf(nx, ny, 0.79);
    let inner_mask = smoothstep(0.014, -0.014, inner_d);
    let screen = mix3([0.11, 0.12, 0.16], [0.05, 0.06, 0.08], t);
    let inner_rim = smoothstep(-0.025, 0.0, inner_d) * 0.28;
    let screen_shaded = mix3(screen, [0.02, 0.02, 0.03], inner_rim);
    rgb = mix3(rgb, screen_shaded, inner_mask);

    let gloss = ((0.30 - (nx + ny) * 0.42).clamp(0.0, 1.0)) * 0.05 * inner_mask;
    rgb = mix3(rgb, [1.0, 1.0, 1.0], gloss);

    let d_top = sd_segment(nx, ny, -0.43, -0.25, -0.17, -0.07);
    let d_bot = sd_segment(nx, ny, -0.17, -0.07, -0.43, 0.11);
    let d_bar = sd_segment(nx, ny, -0.06, 0.15, 0.22, 0.15);
    let d_glyph = d_top.min(d_bot).min(d_bar);

    let glyph_fill = smoothstep(0.052, 0.034, d_glyph);
    rgb = mix3(rgb, [0.94, 0.96, 0.99], glyph_fill);
    [rgb[0], rgb[1], rgb[2], outer_a]
}

fn recycle_papers_sample(nx: f32, ny: f32, top_y: f32) -> [f32; 4] {
    if ny > top_y + 0.08 {
        return [0.0; 4];
    }
    let d1 = sd_rot_box([nx, ny], [-0.19, top_y - 0.05], -0.34, [0.15, 0.18], 0.035);
    let d2 = sd_rot_box([nx, ny], [0.16, top_y - 0.04], 0.30, [0.15, 0.17], 0.035);
    let d3 = sd_rot_box([nx, ny], [0.01, top_y - 0.10], 0.07, [0.16, 0.20], 0.035);

    let mut rgb = [0.0_f32; 3];
    let mut alpha = 0.0_f32;
    for (d, bright) in [(d1, 0.91), (d2, 0.94), (d3, 1.0)] {
        let mask = smoothstep(0.015, -0.015, d);
        if mask > 0.001 {
            let shade = bright - ((ny - (top_y - 0.24)) * 0.35).clamp(0.0, 0.18);
            let edge = smoothstep(-0.025, 0.0, d) * 0.14;
            let col = [
                (0.95 * shade - edge).clamp(0.0, 1.0),
                (0.97 * shade - edge * 0.6).clamp(0.0, 1.0),
                (1.00 * shade).clamp(0.0, 1.0),
            ];
            rgb = mix3(rgb, col, mask);
            alpha = alpha + mask * (1.0 - alpha);
        }
    }
    [rgb[0], rgb[1], rgb[2], alpha]
}

fn recycle_bin_sample(nx: f32, ny: f32, full: bool) -> [f32; 4] {
    let top_y = -0.52_f32;
    let bot_y = 0.72_f32;
    let vt = ((ny - top_y) / (bot_y - top_y)).clamp(0.0, 1.0);
    let half_w = 0.60 - vt * 0.17;
    let d_bowl = ((nx / 0.60).powi(2) + ((ny - top_y) / 0.145).powi(2)).sqrt() - 1.0;

    let mut rgb = [0.0_f32; 3];
    let mut alpha = 0.0_f32;

    let well_a = smoothstep(0.015, -0.015, d_bowl * 0.24);
    if well_a > 0.001 {
        let t_depth = ((ny - (top_y - 0.14)) / 0.29).clamp(0.0, 1.0);
        rgb = mix3([0.15, 0.18, 0.24], [0.34, 0.40, 0.49], t_depth);
        alpha = well_a;
    }

    if full {
        let paper = recycle_papers_sample(nx, ny, top_y);
        if paper[3] > 0.001 {
            rgb = mix3(rgb, [paper[0], paper[1], paper[2]], paper[3]);
            alpha = alpha.max(paper[3]);
        }
    }

    let front_rim_wall = ny >= top_y - 0.01;
    let bot_ellipse = ((nx / 0.43).powi(2) + ((ny - bot_y) / 0.078).powi(2)).sqrt();
    if ny >= top_y - 0.02 && ny <= bot_y + 0.09 {
        let side_d = nx.abs() - half_w;
        let in_bot = if ny > bot_y {
            (bot_ellipse - 1.0) * 0.24
        } else {
            -1.0
        };
        let body_sdf = side_d.max(in_bot).max(top_y - ny);
        let top_cut = if front_rim_wall { 1.0 } else { 0.0 };
        let body_a = smoothstep(0.016, -0.016, body_sdf) * top_cut;
        if body_a > 0.001 {
            let xn = (nx / half_w).clamp(-1.0, 1.0);
            let cyl = (1.0 - (xn + 0.30).powi(2) * 0.52).clamp(0.32, 1.0);
            let flutes = 0.055 * (xn * std::f32::consts::PI * 9.0).cos();
            let lip_ao = smoothstep(top_y + 0.12, top_y, ny) * 0.16;
            let foot_ring = smoothstep(0.05, 0.0, (vt - 0.94).abs()) * 0.10;
            let base = mix3(
                [0.52, 0.57, 0.65],
                [0.95, 0.97, 0.99],
                cyl + flutes - lip_ao + foot_ring,
            );
            let bounce = smoothstep(0.75, 0.98, xn) * 0.14;
            let shaded = mix3(base, [0.98, 0.99, 1.0], bounce);
            rgb = mix3(rgb, shaded, body_a);
            alpha = alpha.max(body_a * 0.96);
        }
    }

    let rim_ring = (d_bowl * 0.28).abs() - 0.022;
    let rim_a = smoothstep(0.014, -0.014, rim_ring);
    if rim_a > 0.001 {
        let rt = ((ny - (top_y - 0.145)) / 0.29).clamp(0.0, 1.0);
        let rim_col = mix3([1.0, 1.0, 1.0], [0.66, 0.72, 0.80], rt);
        rgb = mix3(rgb, rim_col, rim_a);
        alpha = alpha.max(rim_a);
    }
    [rgb[0], rgb[1], rgb[2], alpha]
}

fn sample_icon_bilinear(icon: &ExtractedIconRgba, u: f32, v: f32) -> [f32; 4] {
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return [0.0; 4];
    }
    let fx = u * (icon.width.saturating_sub(1)) as f32;
    let fy = v * (icon.height.saturating_sub(1)) as f32;
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(icon.width.saturating_sub(1));
    let y1 = (y0 + 1).min(icon.height.saturating_sub(1));
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let px = |x: u32, y: u32| -> [f32; 4] {
        let i = ((y * icon.width + x) * 4) as usize;
        [
            icon.pixels_rgba[i] as f32 / 255.0,
            icon.pixels_rgba[i + 1] as f32 / 255.0,
            icon.pixels_rgba[i + 2] as f32 / 255.0,
            icon.pixels_rgba[i + 3] as f32 / 255.0,
        ]
    };
    let (p00, p10, p01, p11) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
    let mut out = [0.0_f32; 4];
    for c in 0..4 {
        let top = p00[c] + (p10[c] - p00[c]) * tx;
        let bot = p01[c] + (p11[c] - p01[c]) * tx;
        out[c] = top + (bot - top) * ty;
    }
    out
}

fn trim_transparent_padding(
    raw: ExtractedIconRgba,
    target_sz: u32,
    soften_sharp_square: bool,
) -> ExtractedIconRgba {
    let w = raw.width as usize;
    let h = raw.height as usize;
    if w < 16 || h < 16 {
        return raw;
    }
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * w + x) * 4;
        [
            raw.pixels_rgba[i],
            raw.pixels_rgba[i + 1],
            raw.pixels_rgba[i + 2],
            raw.pixels_rgba[i + 3],
        ]
    };
    // Threshold > 96 ignores Windows Shell's faint 1px placeholder frame (alpha ~21..60)
    // drawn around 48px-inside-128px Jumbo icons (e.g. Prizrak-Box).
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0_usize, 0_usize);
    for y in 0..h {
        for x in 0..w {
            if px(x, y)[3] > 96 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x >= max_x || min_y >= max_y {
        return raw;
    }
    let span = (max_x - min_x + 1).max(max_y - min_y + 1) as f32;
    let fill_ratio = span / (w.max(h) as f32);
    // Leave already-full icons completely untouched (preserves Docker/Firefox/Edge/Obsidian/VS Code shapes!).
    if !(0.12..0.76).contains(&fill_ratio) {
        return raw;
    }
    // Round corners ONLY when the trimmed icon itself is a sharp opaque square.
    let corners_opaque = [
        px(min_x, min_y),
        px(max_x, min_y),
        px(min_x, max_y),
        px(max_x, max_y),
    ]
    .iter()
    .filter(|p| p[3] > 210)
    .count()
        == 4;
    let pad_span = (span * 1.12).min(w.max(h) as f32);
    let cx = (min_x + max_x) as f32 * 0.5 / w as f32;
    let cy = (min_y + max_y) as f32 * 0.5 / h as f32;
    let half_u = (pad_span * 0.5) / w as f32;
    let half_v = (pad_span * 0.5) / h as f32;
    let round_corners = soften_sharp_square && corners_opaque;
    let sharpen = fill_ratio < 0.56;
    let texel_u = 1.0 / w as f32;
    let texel_v = 1.0 / h as f32;
    render_supersampled(target_sz, |nx, ny| {
        let u = cx + nx * half_u;
        let v = cy + ny * half_v;
        let mut s = sample_icon_bilinear(&raw, u, v);
        if sharpen {
            let l = sample_icon_bilinear(&raw, u - texel_u, v);
            let r = sample_icon_bilinear(&raw, u + texel_u, v);
            let t = sample_icon_bilinear(&raw, u, v - texel_v);
            let b = sample_icon_bilinear(&raw, u, v + texel_v);
            for c in 0..3 {
                let avg = (l[c] + r[c] + t[c] + b[c]) * 0.25;
                s[c] = (s[c] + (s[c] - avg) * 0.55).clamp(0.0, s[3].max(0.001));
            }
        }
        if round_corners {
            let d = squircle_sdf(nx, ny, 0.88);
            s[3] *= smoothstep(0.018, -0.018, d);
        }
        s
    })
}

fn downloads_folder_sample(nx: f32, ny: f32) -> [f32; 4] {
    let tab_d = sd_rot_box([nx, ny], [-0.42, -0.50], 0.0, [0.36, 0.14], 0.08);
    let back_d = sd_rot_box([nx, ny], [0.0, -0.04], 0.0, [0.78, 0.54], 0.12);
    let back_sd = tab_d.min(back_d);
    let front_d = sd_rot_box([nx, ny], [0.0, 0.14], 0.0, [0.79, 0.48], 0.12);
    let shadow_d = sd_rot_box([nx, ny], [0.0, 0.65], 0.0, [0.68, 0.05], 0.04);

    if front_d <= 0.0 {
        let t = ((ny + 0.34) / 0.96).clamp(0.0, 1.0);
        let mut r = 0.36 - 0.21 * t;
        let mut g = 0.76 - 0.22 * t;
        let mut b = 1.00 - 0.10 * t;
        if ny < -0.26 {
            let rim = ((-0.26 - ny) / 0.08).clamp(0.0, 1.0);
            r += 0.16 * rim;
            g += 0.12 * rim;
        }
        // Clean recessed macOS downward arrow glyph.
        let shaft = nx.abs() < 0.075 && (-0.08..=0.22).contains(&ny);
        let head = (0.09..=0.31).contains(&ny) && nx.abs() <= (0.31 - ny) * 1.15;
        let bar = nx.abs() < 0.24 && (0.34..=0.40).contains(&ny);
        if shaft || head || bar {
            r = r * 0.58 + 0.05;
            g = g * 0.58 + 0.18;
            b = b * 0.62 + 0.34;
        }
        let aa = (1.0 - smoothstep(-0.025, 0.025, front_d)).clamp(0.0, 1.0);
        return [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), aa];
    }
    if back_sd <= 0.0 {
        let aa = (1.0 - smoothstep(-0.025, 0.025, back_sd)).clamp(0.0, 1.0);
        return [0.20, 0.56, 0.90, aa];
    }
    if shadow_d < 0.12 {
        let sh = (1.0 - smoothstep(0.0, 0.12, shadow_d)) * 0.24;
        return [0.0, 0.0, 0.0, sh];
    }
    [0.0, 0.0, 0.0, 0.0]
}
