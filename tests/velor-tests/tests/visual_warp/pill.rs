use super::{GpuDevice, PanelRenderEngine, create_warp_targets, read_pixels};
use render_engine::{capture_dxgi::DesktopCaptureRoi, glass::Pill, icon_atlas::IconGpuCache};

const W: u32 = 416;
const H: u32 = 84;

fn at(pixels: &[u8], x: u32, y: u32) -> &[u8] {
    let i = ((y * W + x) * 4) as usize;
    &pixels[i..i + 4]
}

#[test]
fn live_pill_preserves_bar_and_only_refracts_bass_at_the_edge() {
    let gpu = GpuDevice::create_warp(false).expect("WARP");
    let engine = PanelRenderEngine::new(&gpu.device, None).expect("built-in shaders");
    let (rt, rtv, staging) = create_warp_targets(&gpu, W, H);
    let mut cap = DesktopCaptureRoi::new(&gpu.device, W, H).unwrap();
    let render = |cap: &DesktopCaptureRoi, p: &Pill| {
        // SAFETY: this test owns the target on the same WARP device.
        unsafe {
            gpu.context.ClearRenderTargetView(&rtv, &[0., 1., 0., 1.]);
        }
        engine.draw_pill(&gpu.context, &rtv, Some(cap), p);
        read_pixels(&gpu, &rt, &staging, W, H)
    };
    let mut outputs = Vec::new();
    for pattern in 0..3 {
        let mut bgra = vec![0; (W * H * 4) as usize];
        for (i, px) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let val = match pattern {
                0 => 15,
                1 => 245,
                _ => {
                    if (i / 7).is_multiple_of(2) {
                        248
                    } else {
                        1
                    }
                }
            };
            px.copy_from_slice(&[val, val, val, 255]);
        }
        assert!(cap.upload_bgra_fallback(&gpu.context, W, H, &bgra));
        for rect in [[136., 31., 144., 22.], [26., 8., 364., 68.]] {
            let pill = Pill {
                rect,
                ..Pill::default()
            };
            let still = render(&cap, &pill);
            let pulse = Pill {
                bass: 1.,
                time_sec: 1.4,
                ..pill
            };
            let active = render(&cap, &pulse);
            assert_eq!(at(&still, 0, 0), [0, 255, 0, 255]);
            assert!(still != active, "bass must change the caustic");
            assert_eq!(at(&still, W / 2, H / 2), at(&active, W / 2, H / 2));
            assert!(at(&still, W / 2, H / 2)[..3].iter().all(|&ch| ch < 115));
            for paused in [
                Pill { bass: 0., ..pulse },
                Pill {
                    bass: 0.002,
                    ..pulse
                },
                Pill {
                    on_battery: true,
                    ..pulse
                },
                Pill {
                    reduced: true,
                    ..pulse
                },
            ] {
                assert!(
                    still == render(&cap, &paused),
                    "disabled caustic must be bit-identical"
                );
            }
            outputs.push(at(&still, W / 2, H / 2).to_vec());
        }
    }
    assert_ne!(outputs[0], outputs[2]);
}

#[test]
fn cover_uses_rounded_mask_and_respects_fade() {
    let gpu = GpuDevice::create_warp(false).unwrap();
    let engine = PanelRenderEngine::new(&gpu.device, None).unwrap();
    let (rt, rtv, staging) = create_warp_targets(&gpu, W, H);
    let mut cache = IconGpuCache::new(1);
    let srv = cache
        .get_or_upload(&gpu.device, "test", 16, 16, &[255, 0, 0, 255].repeat(256))
        .unwrap();
    // SAFETY: the target is local and belongs to the same WARP device.
    unsafe {
        gpu.context.ClearRenderTargetView(&rtv, &[0.; 4]);
    }
    engine.draw_cover(&gpu.context, &rtv, srv, [40., 20., 40., 40.], 10., 0.5);
    let pixels = read_pixels(&gpu, &rt, &staging, W, H);
    assert_eq!(at(&pixels, 40, 20), [0; 4]);
    assert!((127..=128).contains(&at(&pixels, 60, 40)[3]));
    assert_eq!(at(&pixels, 60, 40)[2], at(&pixels, 60, 40)[3]);
}

#[test]
fn satellite_is_not_clipped_and_disabled_glow_is_time_invariant() {
    let gpu = GpuDevice::create_warp(false).unwrap();
    let engine = PanelRenderEngine::new(&gpu.device, None).unwrap();
    let (rt, rtv, staging) = create_warp_targets(&gpu, W, H);
    let render = |p: &Pill| {
        unsafe {
            gpu.context.ClearRenderTargetView(&rtv, &[0.; 4]);
        }
        engine.draw_pill(&gpu.context, &rtv, None, p);
        read_pixels(&gpu, &rt, &staging, W, H)
    };
    let p = Pill {
        rect: [100., 30., 88., 20.],
        radius: 10.,
        orb: [206., 40., 10., 0.],
        effect: [2., 0., 1., 1.],
        ..Default::default()
    };
    let still = render(&p);
    assert!(at(&still, 206, 40)[3] > 200);
    assert_eq!(at(&still, 240, 40)[3], 0);
    assert_eq!(
        still,
        render(&Pill {
            time_sec: 700.,
            ..p
        })
    );
    let active = Pill {
        effect: [2., 1., 1., 1.],
        time_sec: 0.7,
        ..p
    };
    assert_ne!(still, render(&active));
    for disabled in [
        Pill {
            on_battery: true,
            ..active
        },
        Pill {
            reduced: true,
            ..active
        },
    ] {
        assert_eq!(
            render(&disabled),
            render(&Pill {
                time_sec: 70.,
                ..disabled
            })
        );
    }
    assert_eq!(
        at(
            &render(&Pill {
                reduced: true,
                ..active
            }),
            206,
            40
        )[3],
        0
    );
}

#[test]
fn expanded_card_deep_blur_suppresses_sharp_background_bands() {
    let gpu = GpuDevice::create_warp(false).unwrap();
    let mut engine = PanelRenderEngine::new(&gpu.device, None).unwrap();
    let (rt, rtv, staging) = create_warp_targets(&gpu, W, H);
    let mut cap = DesktopCaptureRoi::new(&gpu.device, W, H).unwrap();
    let mut pixels = vec![];
    for y in 0..H {
        for x in 0..W {
            let v = if ((x + y) / 4).is_multiple_of(2) {
                255
            } else {
                0
            };
            pixels.extend([v, 0, 255 - v, 255]);
        }
    }
    assert!(cap.upload_bgra_fallback(&gpu.context, W, H, &pixels));
    unsafe {
        gpu.context.ClearRenderTargetView(&rtv, &[0.; 4]);
    }
    engine.draw_pill_glass(
        &gpu,
        &rtv,
        Some(&cap),
        &Pill {
            rect: [10., 5., 396., 74.],
            radius: 14.,
            shadow: true,
            ..Default::default()
        },
    );
    let blurred = read_pixels(&gpu, &rt, &staging, W, H);
    let mut difference = 0u32;
    for x in 50..350 {
        let a = at(&blurred, x, 42);
        let b = at(&blurred, x + 1, 42);
        difference += a[0].abs_diff(b[0]) as u32 + a[2].abs_diff(b[2]) as u32;
        assert!(a[3] > 250);
    }
    assert!(
        difference < 1500,
        "Kawase background retained sharp bands: {difference}"
    );
}
