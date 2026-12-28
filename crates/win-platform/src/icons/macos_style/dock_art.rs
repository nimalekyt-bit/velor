use super::{mix3, sd_rot_box, sd_segment, smoothstep};

/// Directional sheen and a rounded bevel, shaded in icon space once at upload.
pub(super) fn tile_finish(mut rgb: [f32; 3], x: f32, y: f32, d: f32) -> [f32; 3] {
    let edge = smoothstep(-0.09, -0.006, d);
    let line = smoothstep(-0.036, -0.012, d);
    let n = (-0.65 * y - 0.35 * x).clamp(-1.0, 1.0);
    let spec = (-((x + 0.41) * 2.5).powi(2) - ((y + 0.72) * 2.8).powi(2)).exp();
    rgb = mix3(rgb, [0.02, 0.055, 0.13], edge * (0.19 - 0.16 * n));
    rgb = mix3(rgb, [1.0; 3], line * (0.28 + 0.26 * n));
    mix3(rgb, [0.91, 0.98, 1.0], spec * 0.23)
}

pub(super) fn downloads_folder_sample(x: f32, y: f32) -> [f32; 4] {
    let p = [x, y];
    let back = sd_rot_box(p, [0., 0.02], 0., [0.725, 0.49], 0.113).min(sd_rot_box(
        p,
        [-0.448, -0.475],
        0.,
        [0.281, 0.102],
        0.109,
    ));
    let mut color = mix3(
        [0.08, 0.34, 0.84],
        [0.36, 0.85, 1.],
        (-y + 0.21).clamp(0., 1.),
    );
    let mut alpha = smoothstep(0.012, -0.012, back);
    color = mix3(color, [0.82, 0.96, 1.], smoothstep(-0.04, 0., back) * 0.68);
    for (cy, rot, lum) in [(-0.188, -0.047, 0.88), (-0.134, 0.025, 1.)] {
        let sheet = sd_rot_box(p, [0., cy], rot, [0.66, 0.235], 0.064);
        let opacity = smoothstep(0.012, -0.012, sheet);
        color = mix3(color, [0.89 * lum, 0.98 * lum, lum], opacity);
        alpha = alpha.max(opacity);
    }
    let front = sd_rot_box(
        [x * (1. + 0.052 * y), y],
        [0., 0.18],
        0.,
        [0.757, 0.363],
        0.117,
    );
    let coverage = smoothstep(0.012, -0.012, front);
    let t = ((y + 0.3) / 0.96).clamp(0., 1.);
    let mut face = mix3([0.29, 0.81, 1.], [0.02, 0.34, 0.87], t);
    let light = ((-3.1 * (x + 0.38).powi(2) - 6.5 * (y + 0.28).powi(2)).exp()) * 0.32;
    face = mix3(face, [0.85, 1., 1.], light);
    face = tile_finish(face, x, y, front);
    let arrow = |v: f32| {
        sd_segment(x, v, 0., -0.071, 0., 0.289)
            .min(sd_segment(x.abs(), v, 0., 0.293, 0.171, 0.121))
            .min(sd_segment(x, v, -0.205, 0.431, 0.205, 0.431))
    };
    let shade = arrow(y - 0.028);
    let ink = arrow(y);
    face = mix3(
        face,
        [0., 0.16, 0.52],
        0.7 * smoothstep(0.104, 0.022, shade),
    );
    face = mix3(face, [0.97, 1., 1.], smoothstep(0.052, 0.036, ink));
    color = mix3(color, face, coverage);
    [color[0], color[1], color[2], alpha.max(coverage)]
}
