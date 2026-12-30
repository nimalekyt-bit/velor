use super::*;
use render_engine::materials::live_wallpaper::{LiveWallpaperRenderer, LiveWallpaperUniforms};

fn draw(
    gpu: &GpuDevice,
    renderer: &LiveWallpaperRenderer,
    w: u32,
    h: u32,
    rect: [f32; 4],
    mode: u32,
    time_sec: f32,
) -> Vec<u8> {
    let (tex, rtv, staging) = create_warp_targets(gpu, w, h);
    let theme = ThemeConfig::builtin("liquid_glass_dark").unwrap();
    let c = theme.accent_color;
    let b = theme.tint_color;
    let uniforms = LiveWallpaperUniforms {
        surface_size: [w as f32, h as f32],
        cursor_uv: [0.61, 0.55],
        cursor_vel: [0.; 2],
        drag_active: 0.,
        virtual_aspect: w as f32 / h as f32 / rect[2],
        monitor_rect: rect,
        drag_rect: [0.; 4],
        ripples: [[0.; 4]; 4],
        primary_color: [
            c[0] * 0.75 + 0.08,
            c[1] * 0.62 + 0.12,
            c[2] * 0.85 + 0.12,
            1.0,
        ],
        accent_color: c,
        base_color: [
            b[0] * 0.6 + 0.02,
            b[1] * 0.6 + 0.03,
            b[2] * 0.65 + 0.06,
            1.0,
        ],
        time_sec,
        audio_level: 0.,
        sound: [0.; 4],
        finger: [[0.; 4]; 12],
        mode: mode as f32,
        speed: 1.,
        intensity: 1.,
        interactive: 1.,
        bloom: 1.,
        detail: 1.,
    };
    renderer.render(&gpu.context, &rtv, w, h, &uniforms);
    read_pixels(gpu, &tex, &staging, w, h)
}

#[test]
fn live_scenes_animate_and_match_a_single_panorama() {
    let gpu = GpuDevice::create_warp(false).unwrap();
    let shader_path = std::env::var_os("VELOR_TEST_SHADER_DIR").map(PathBuf::from);
    let mut renderer = LiveWallpaperRenderer::new(&gpu.device, shader_path.as_deref()).unwrap();
    let jpeg = include_bytes!("../../../../assets/previews/rain_city_bg.jpg");
    let rgba = win_platform::image_decode::decode_bytes_scaled_rgba(jpeg, 1280, 720).unwrap();
    renderer.set_rain_backdrop_rgba(&gpu.device, 1280, 720, &rgba);
    let output = std::env::var_os("VELOR_SCENE_FRAMES").map(PathBuf::from);
    let full = [0., 0., 1., 1.];
    for mode in 0..4 {
        let initial = draw(&gpu, &renderer, 512, 144, full, mode, 7.0);
        let later = draw(&gpu, &renderer, 512, 144, full, mode, 8.0);
        assert!(initial.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        let moved = initial
            .iter()
            .zip(&later)
            .filter(|(a, b)| a.abs_diff(**b) > 1)
            .count();
        println!("scene {mode} changed channels {moved}");
        assert!(moved > 100, "static scene {mode}");
        for side in 0..2 {
            let part = draw(
                &gpu,
                &renderer,
                256,
                144,
                [side as f32 * 0.5, 0., 0.5, 1.],
                mode,
                7.,
            );
            let mut errors = 0usize;
            for (y, row) in part.as_chunks::<1024>().0.iter().enumerate() {
                let start = y * 2048 + side * 1024;
                errors += row
                    .iter()
                    .zip(&initial[start..start + 1024])
                    .filter(|(a, b)| a.abs_diff(**b) > 2)
                    .count();
            }
            assert!(
                errors < part.len() / 1000,
                "mode {mode}, side {side}, {errors} mismatched channels"
            );
        }
        if let Some(dir) = &output {
            let pixels = draw(&gpu, &renderer, 1280, 720, full, mode, 7.);
            std::fs::write(dir.join(format!("scene{mode}.bgra")), pixels).unwrap();
            if mode == 2 {
                use std::io::Write;
                let mut file = std::fs::File::create(dir.join("rain-motion.bgra")).unwrap();
                for i in 0..72 {
                    file.write_all(&draw(
                        &gpu,
                        &renderer,
                        640,
                        360,
                        full,
                        mode,
                        7. + i as f32 / 24.,
                    ))
                    .unwrap();
                }
            }
        }
    }
    if let Some(dir) = std::env::var_os("VELOR_WINTER_FRAME").map(PathBuf::from) {
        let wjpg = include_bytes!("../../../../assets/previews/winter_bg.jpg");
        let wrgba = win_platform::image_decode::decode_bytes_scaled_rgba(wjpg, 1920, 1080).unwrap();
        renderer.set_winter_backdrop_rgba(&gpu.device, 1920, 1080, &wrgba);
        let sjpg = include_bytes!("../../../../assets/previews/sakura_bg.jpg");
        let srgba = win_platform::image_decode::decode_bytes_scaled_rgba(sjpg, 1920, 1080).unwrap();
        renderer.set_sakura_backdrop_rgba(&gpu.device, 1920, 1080, &srgba);
        let spng = include_bytes!("../../../../assets/previews/sakura_petals.png");
        let prgba = win_platform::image_decode::decode_bytes_scaled_rgba(spng, 1024, 1024).unwrap();
        renderer.set_sakura_petals_rgba(&gpu.device, 1024, 1024, &prgba);
        let ajpg = include_bytes!("../../../../assets/previews/aurora_bg.jpg");
        let argba = win_platform::image_decode::decode_bytes_scaled_rgba(ajpg, 1920, 1080).unwrap();
        renderer.set_aurora_backdrop_rgba(&gpu.device, 1920, 1080, &argba);
        let stjpg = include_bytes!("../../../../assets/previews/space_bg.jpg");
        let strgba =
            win_platform::image_decode::decode_bytes_scaled_rgba(stjpg, 1920, 1080).unwrap();
        renderer.set_space_backdrop_rgba(&gpu.device, 1920, 1080, &strgba);
        for m in [0_u32, 1, 3, 4] {
            let img = draw(&gpu, &renderer, 1280, 720, full, m, 7.2);
            std::fs::write(dir.join(format!("up_{m}.bgra")), img).unwrap();
        }
        // Export cosmos comet right mid-flight for pixel-level visual inspection.
        let comet_a = draw(&gpu, &renderer, 1280, 720, full, 3, 0.25);
        std::fs::write(dir.join("space_comet_a.bgra"), comet_a).unwrap();
        let comet_b = draw(&gpu, &renderer, 1280, 720, full, 3, 0.85);
        std::fs::write(dir.join("space_comet_b.bgra"), comet_b).unwrap();
        // Export separate aurora sky-click & lake-click + waves cursor interaction!
        let (tex_a, rtv_a, stg_a) = create_warp_targets(&gpu, 1280, 720);
        let theme_a = ThemeConfig::builtin("liquid_glass_dark").unwrap();
        let make_u = |mode: f32,
                      cursor_uv: [f32; 2],
                      cursor_vel: [f32; 2],
                      ripples: [[f32; 4]; 4],
                      finger: [[f32; 4]; 12],
                      time_sec: f32| LiveWallpaperUniforms {
            surface_size: [1280., 720.],
            cursor_uv,
            cursor_vel,
            drag_active: 0.,
            virtual_aspect: 16. / 9.,
            monitor_rect: full,
            drag_rect: [0.; 4],
            ripples,
            primary_color: [0.3, 0.45, 0.65, 1.],
            accent_color: theme_a.accent_color,
            base_color: [0.05, 0.08, 0.12, 1.],
            time_sec,
            audio_level: 0.,
            sound: [0.; 4],
            finger,
            mode,
            speed: 1.,
            intensity: 1.,
            interactive: 1.,
            bloom: 1.,
            detail: 1.,
        };
        let empty_f = [[0.; 4]; 12];
        let aur_sky = make_u(
            1.,
            [0.46, 0.35],
            [0.9, -0.2],
            [[0.46, 0.32, 0.42, 1.], [0.; 4], [0.; 4], [0.; 4]],
            empty_f,
            4.0,
        );
        renderer.render(&gpu.context, &rtv_a, 1280, 720, &aur_sky);
        std::fs::write(
            dir.join("aurora_sky_click.bgra"),
            read_pixels(&gpu, &tex_a, &stg_a, 1280, 720),
        )
        .unwrap();
        let aur_lake = make_u(
            1.,
            [0.54, 0.89],
            [0.4, 0.1],
            [[0.54, 0.90, 0.50, 1.], [0.; 4], [0.; 4], [0.; 4]],
            empty_f,
            4.0,
        );
        renderer.render(&gpu.context, &rtv_a, 1280, 720, &aur_lake);
        std::fs::write(
            dir.join("aurora_lake_click.bgra"),
            read_pixels(&gpu, &tex_a, &stg_a, 1280, 720),
        )
        .unwrap();
        let mut w_finger = [[0.; 4]; 12];
        for (idx, x) in [0.62_f32, 0.56, 0.49, 0.42, 0.36].into_iter().enumerate() {
            w_finger[idx] = [
                x,
                0.46 + (idx as f32 * 0.4).sin() * 0.05,
                idx as f32 * 0.055,
                1.,
            ];
        }
        let waves_u = make_u(
            0.,
            [0.62, 0.46],
            [1.4, -0.35],
            [[0.42, 0.58, 0.48, 1.], [0.; 4], [0.; 4], [0.; 4]],
            w_finger,
            7.2,
        );
        renderer.render(&gpu.context, &rtv_a, 1280, 720, &waves_u);
        std::fs::write(
            dir.join("waves_interact.bgra"),
            read_pixels(&gpu, &tex_a, &stg_a, 1280, 720),
        )
        .unwrap();
        let sak_u = make_u(
            4.,
            [0.52, 0.80],
            [0.8, 0.05],
            [[0.48, 0.82, 0.42, 1.], [0.; 4], [0.; 4], [0.; 4]],
            empty_f,
            7.2,
        );
        renderer.render(&gpu.context, &rtv_a, 1280, 720, &sak_u);
        std::fs::write(
            dir.join("sakura_click.bgra"),
            read_pixels(&gpu, &tex_a, &stg_a, 1280, 720),
        )
        .unwrap();
        let sp_u = make_u(
            3.,
            [0.61, 0.55],
            [0.3, -0.1],
            [[0.36, 0.50, 0.35, 1.], [0.; 4], [0.; 4], [0.; 4]],
            empty_f,
            7.2,
        );
        renderer.render(&gpu.context, &rtv_a, 1280, 720, &sp_u);
        std::fs::write(
            dir.join("space_click.bgra"),
            read_pixels(&gpu, &tex_a, &stg_a, 1280, 720),
        )
        .unwrap();
        let aur_t2 = draw(&gpu, &renderer, 1280, 720, full, 1, 9.5);
        std::fs::write(dir.join("aurora_t2.bgra"), aur_t2).unwrap();
        let (tex, rtv, staging) = create_warp_targets(&gpu, 1280, 720);
        let theme = ThemeConfig::builtin("liquid_glass_dark").unwrap();
        let mut finger = [[0.; 4]; 12];
        for (idx, x) in [0.18_f32, 0.24, 0.30, 0.36, 0.42].into_iter().enumerate() {
            finger[idx] = [x, 0.30 + idx as f32 * 0.03, idx as f32 * 0.06, 1.];
        }
        let uniforms = LiveWallpaperUniforms {
            surface_size: [1280., 720.],
            cursor_uv: [0.18, 0.30],
            cursor_vel: [-1.2, -0.3],
            drag_active: 0.,
            virtual_aspect: 16. / 9.,
            monitor_rect: full,
            drag_rect: [0.; 4],
            ripples: [[0.; 4]; 4],
            primary_color: [0.3, 0.45, 0.65, 1.],
            accent_color: theme.accent_color,
            base_color: [0.05, 0.08, 0.12, 1.],
            time_sec: 7.4,
            audio_level: 0.,
            sound: [0.; 4],
            finger,
            mode: 5.,
            speed: 1.,
            intensity: 1.,
            interactive: 1.,
            bloom: 1.,
            detail: 1.,
        };
        renderer.render(&gpu.context, &rtv, 1280, 720, &uniforms);
        let wiped = read_pixels(&gpu, &tex, &staging, 1280, 720);
        std::fs::write(dir.join("up_5_winter_wiped.bgra"), wiped).unwrap();
    }
}
