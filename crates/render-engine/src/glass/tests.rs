use super::*;

#[test]
fn local_regions_protect_inverted_text_and_detect_high_frequency_detail() {
    let mut bgra = vec![0; 210 * 27 * 4];
    for (n, pixel) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = n % 210;
        let c = match x {
            0..70 => 8,
            70..140 => 248,
            _ => {
                if n % 2 == 0 {
                    0
                } else {
                    255
                }
            }
        };
        pixel.copy_from_slice(&[c, c, c, 255]);
    }
    let map = ContrastMap::from_bgra(210, 27, &bgra);
    let patches = [2., 72., 142.].map(|x| map.sample([x, 2., 65., 20.], 0.2));
    let [dark, light, busy] = patches;
    assert!(dark.luma < 0.05 && dark.variation < 0.01);
    assert!(light.luma > 0.95 && light.variation < 0.01);
    assert!(busy.high > 0.95 && busy.low < 0.05 && busy.variation > 0.90);
    let [a, b, c] = patches.map(|s| Contrast::default().resolve(s, [0.; 4], 0., false));
    assert!(a.fg[0] > 0.9 && b.fg[0] < 0.1);
    assert_eq!(a.scrim[3] + b.scrim[3], 0.);
    assert!(c.scrim[3] > 0.5);
}

#[test]
fn bgra_channel_order_and_missing_capture_are_handled() {
    let blue = ContrastMap::from_bgra(1, 1, &[255, 0, 0, 255]);
    assert!((0.26..0.28).contains(&blue.sample([0., 0., 1., 1.], 1.).luma));
    for rect in [[-50., 0., 1., 2.], [0.; 4], [f32::NAN, 0., 1., 1.]] {
        assert_eq!(blue.sample(rect, 0.7), Sample::flat(0.7));
    }
    assert_eq!(
        ContrastMap::from_bgra(20, 10, &[]).sample([1.; 4], 0.3),
        Sample::flat(0.3)
    );
}

#[test]
fn motion_hysteresis_and_reduced_motion_do_not_require_a_timer() {
    let mut state = Contrast::default();
    let mut ink = state.resolve(Sample::flat(0.14), [0.; 4], 0.01, false);
    for value in [0.54, 0.48, 0.52, 0.57] {
        ink = state.resolve(Sample::flat(value), [0.; 4], 0.01, false);
        assert!(ink.fg[0] > 0.9);
    }
    let smoother = state.resolve(Sample::flat(0.12), [0.; 4], 0.012, false);
    assert!(smoother.scrim[3] > 0. && smoother.scrim[3] < ink.scrim[3]);
    let settled = state.resolve(Sample::flat(0.12), [0.; 4], 0., true);
    assert_eq!(settled.scrim[3], 0.);
    assert_eq!(
        settled,
        state.resolve(Sample::flat(0.12), [0.; 4], 0.01, false)
    );
    assert!(state.resolve(Sample::flat(0.12), [1.; 4], 0., true).fg[0] < 0.1);
}

#[test]
fn gpu_reduction_tracks_generation_without_polling_unchanged_frames() {
    let gpu = GpuDevice::create_warp(false).unwrap();
    let (w, h) = (210, 27);
    let mut frame = DesktopCaptureRoi::new(&gpu.device, w, h).unwrap();
    let mut bgra = vec![0; (w * h * 4) as usize];
    for (n, pixel) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let y = if n % 210 < 105 { 8 } else { 240 };
        pixel.copy_from_slice(&[y, y, y, 255]);
    }
    let mut map = ContrastMap::default();
    assert!(frame.upload_bgra_fallback(&gpu.context, w, h, &bgra));
    map.update(&gpu, Some(&frame));
    assert!(map.reduction.is_none());
    let rects = [[12., 4., 65., 20.], [137., 4., 65., 20.]];
    let expected = rects.map(|r| map.sample(r, 0.5));
    assert!(expected[0].high < 0.1 && expected[1].low > 0.90);
    assert!(frame.upload_bgra_fallback(&gpu.context, w, h, &bgra));
    // Simulate a desktop capture with only GPU pixels.
    frame.contrast_grid = None;
    map.update(&gpu, Some(&frame));
    assert!(map.reduction.as_ref().unwrap().pending);
    // Production uses Present to flush the work. This headless test has no swap chain.
    unsafe { gpu.context.Flush() };
    for _ in 0..200 {
        map.update(&gpu, Some(&frame));
        if !map.reduction.as_ref().unwrap().pending {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(rects.map(|r| map.sample(r, 0.5)), expected);
    for _ in 0..50 {
        map.update(&gpu, Some(&frame));
        assert!(!map.reduction.as_ref().unwrap().pending);
    }
    frame.invalidate();
    map.update(&gpu, Some(&frame));
    assert_eq!(map.sample(rects[0], 0.5), Sample::flat(0.5));
}

#[test]
fn ink_retains_contrast_across_srgb_greys_and_saturated_primaries() {
    fn linear(x: f32) -> f32 {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    }
    let mut state = Contrast::default();
    for color in [
        [1., 1., 1.],
        [1., 0., 0.],
        [0., 1., 0.],
        [0., 0., 1.],
        [1., 0., 1.],
        [0., 1., 1.],
        [1., 1., 0.],
    ] {
        for step in (0..=255).chain((0..=255).rev()) {
            let rgb = color.map(|c| c * step as f32 / 255.);
            let bg = lightness(rgb);
            let Ink { fg, scrim } = state.resolve(Sample::flat(bg), [0.; 4], 0.016, false);
            let text = luma([linear(fg[0]), linear(fg[1]), linear(fg[2])]);
            let base =
                luma([0, 1, 2].map(|i| linear(rgb[i] * (1. - scrim[3]) + scrim[i] * scrim[3])));
            let ratio = (text.max(base) + 0.05) / (text.min(base) + 0.05);
            assert!(ratio >= 4.5, "{rgb:?} {text} {base} {ratio}");
        }
    }
}
