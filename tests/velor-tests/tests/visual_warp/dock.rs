use super::*;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use win_platform::icons::extract_app_icon_styled;

const W: u32 = 1000;
const H: u32 = 244;

#[test]
fn dock_preserves_silhouettes_at_rest_and_on_hover() {
    let gpu = GpuDevice::create_warp(false).expect("WARP device");
    let mut engine = PanelRenderEngine::new(&gpu.device, None).unwrap();
    let (texture, rtv, staging) = create_warp_targets(&gpu, W, H);
    let paths = [
        "explorer.exe".to_owned(),
        "wt.exe".to_owned(),
        format!(
            r"{}\..\..\assets\branding\velor.ico",
            env!("CARGO_MANIFEST_DIR")
        ),
        "velor:stack_downloads".to_owned(),
        "velor:recycle_bin_full".to_owned(),
    ];
    let mut cache = IconGpuCache::new(32);
    for path in &paths {
        let icon = extract_app_icon_styled(path, 128, false).unwrap();
        cache
            .get_or_upload(
                &gpu.device,
                path,
                icon.width,
                icon.height,
                &icon.pixels_rgba,
            )
            .unwrap();
    }
    let theme = ThemeConfig::builtin("liquid_glass_dark").unwrap();
    let output = std::env::var_os("VELOR_DOCK_FRAMES").map(PathBuf::from);
    let mut frames = Vec::new();
    let samples = if output.is_some() { 61 } else { 2 };
    for frame in 0..samples {
        let t = frame as f32 / (samples - 1) as f32;
        let hover = if samples == 2 {
            t
        } else {
            (t * std::f32::consts::PI).sin().powi(4)
        };
        let icons = items(&cache, &paths, hover);
        let uniforms = panel(&theme, hover, t);
        engine.render_frame(&RenderFrameRequest {
            device: &gpu.device,
            context: &gpu.context,
            rtv: &rtv,
            width: W,
            height: H,
            bg_srv: None,
            bg_generation: 0,
            frame: &MaterialFrameParams {
                theme: theme.clone(),
                uniforms,
            },
            icons: &icons,
            indicators: &[],
        });
        let pixels = super::read_pixels(&gpu, &texture, &staging, W, H);
        let alpha = |x: u32, y: u32| pixels[((y * W + x) * 4 + 3) as usize];
        if hover > 0.98 {
            assert!(alpha(500, 38) > 225);
        }
        if hover < 0.01 {
            assert_eq!(alpha(500, 38), 0);
        }
        assert_eq!(pixels[3], 0);
        assert!(pixels[((135 * W + 500) * 4 + 3) as usize] > 220);
        if output.is_some() {
            frames.extend(pixels);
        }
    }
    if let Some(path) = output {
        std::fs::write(path, frames).unwrap();
    }
}

fn items<'a>(cache: &'a IconGpuCache, paths: &[String], hover: f32) -> Vec<IconDrawItem<'a>> {
    paths
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let offset = i as f32 - 2.0;
            let influence = hover
                * match i {
                    2 => 1.0,
                    1 | 3 => 0.35,
                    _ => 0.0,
                };
            let size = 108.0 + 52.0 * influence;
            let x = 500.0
                + offset * 142.0
                + offset.signum()
                    * hover
                    * if i == 2 {
                        0.0
                    } else if i == 1 || i == 3 {
                        35.0
                    } else {
                        44.0
                    };
            let mut icon = IconDrawItem::plain(
                [x - size * 0.5, 191.0 - size - 18.2 * influence],
                [size; 2],
                influence,
                1.0,
                cache.get(p).unwrap(),
            );
            icon.glow_mode = 2.0;
            icon.glow_color = [0.24, 0.78, 1.0, 0.92];
            icon.glow_color2 = [0.45, 0.56, 1.0, 1.0];
            icon.glow_params = [1.0, 1.0, 0.0, 1.0 + influence];
            icon.active_energy = if i == 2 { 0.72 } else { 0.0 };
            icon.phase_offset = i as f32 * 0.65;
            icon
        })
        .collect()
}
fn panel(theme: &ThemeConfig, hover: f32, t: f32) -> MaterialUniforms {
    MaterialUniforms {
        surface_size: [W as f32, H as f32],
        panel_center: [500.0, 141.0],
        panel_half_size: [366.0 + 44.0 * hover, 78.0],
        cursor_pos: [500.0, 142.0],
        tint_color: theme.tint_color,
        rim_color: theme.rim_color,
        accent_color: theme.accent_color,
        corner_radius: 48.0,
        squircle_power: theme.squircle_power,
        refraction_ior: theme.refraction_ior,
        chromatic_aberration: theme.chromatic_aberration,
        specular_strength: theme.specular_strength,
        background_luma: -1.0,
        dim_factor: 1.0,
        time_sec: t * 1.6,
        resonance: Default::default(),
    }
}

#[test]
fn music_changes_glass_without_displacing_the_dock_contents() {
    let gpu = GpuDevice::create_warp(false).expect("WARP device");
    let mut engine = PanelRenderEngine::new(&gpu.device, None).unwrap();
    let (texture, rtv, staging) = create_warp_targets(&gpu, W, H);
    let theme = ThemeConfig::builtin("liquid_glass_dark").unwrap();
    let mut render = |resonance: [[f32; 4]; 4]| {
        let mut uniforms = panel(&theme, 0., 0.);
        uniforms.resonance = resonance;
        engine.render_frame(&RenderFrameRequest {
            device: &gpu.device,
            context: &gpu.context,
            rtv: &rtv,
            width: W,
            height: H,
            bg_srv: None,
            bg_generation: 0,
            frame: &MaterialFrameParams {
                theme: theme.clone(),
                uniforms,
            },
            icons: &[],
            indicators: &[],
        });
        super::read_pixels(&gpu, &texture, &staging, W, H)
    };
    let silent = render([[0.; 4]; 4]);
    let alpha = |data: &[u8], x: usize, y: usize| data[(y * W as usize + x) * 4 + 3];
    for mode in 1..=7 {
        let mut music = [
            [0.8, 0.6, 0.45, 0.7],
            [0.75, 0., mode as f32, 1.],
            [0.2, 0.8, 1., 0.7],
            [0.1, 0.6, 0.4, 0.],
        ];
        let lit = render(music);
        assert!(lit != silent, "preset {mode} must light the glass");
        assert!(
            lit.as_chunks::<4>()
                .0
                .iter()
                .zip(silent.as_chunks::<4>().0.iter())
                .all(|(a, b)| a[3] == b[3]),
            "zero deformation changed coverage"
        );
        music[1][1] = 1.5;
        let bent = render(music);
        assert!(
            bent.as_chunks::<4>()
                .0
                .iter()
                .zip(lit.as_chunks::<4>().0.iter())
                .filter(|(a, b)| a[3] != b[3])
                .count()
                > 500
        );
        for x in 200..800 {
            assert_eq!(alpha(&bent, x, 141), alpha(&silent, x, 141));
            assert_eq!(alpha(&bent, x, 0), 0);
        }
        music[1][0] += 0.45;
        assert!(render(music) != bent);
        music[0] = [0.; 4];
        music[3] = [0.; 4];
        assert!(render(music) == silent, "silence changed the material");
    }
}
