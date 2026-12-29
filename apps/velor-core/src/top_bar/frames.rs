use super::*;
thread_local! {
    static FRAME:std::cell::RefCell<Option<Vec<u8>>>=const{std::cell::RefCell::new(None)};
}
pub(super) fn capture(bar: &TopBarController, rctx: &RenderContext) {
    FRAME.with(|v| {
        *v.borrow_mut() = Some(
            bar.dcomp
                .debug_bgra(&rctx.gpu)
                .expect("read native top bar"),
        )
    });
}

use std::path::Path;
use std::time::Duration;
use tray_widgets::media_smtc::MediaNowPlaying;

const W: usize = 2560;
const H: usize = 52;

// Synthetic input for the normal bar renderer, with no access to private media
// or visible desktop pixels. Only the debug test binary can export a frame.
fn scene(kind: &str) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(W * H * 4);
    for y in 0..H {
        for x in 0..W {
            let wave = ((x as f32 * 0.009 + y as f32 * 0.03).sin() * 10. + 10.) as u8;
            let rgb = match kind {
                "light" => [233 + wave, 234 + wave, 255],
                "dark" => [7 + wave, 13 + wave, 29 + wave],
                _ => {
                    let bands = [
                        [10, 23, 61],
                        [245, 206, 63],
                        [232, 65, 95],
                        [255, 250, 220],
                        [24, 54, 143],
                        [11, 187, 181],
                        [231, 243, 250],
                        [73, 32, 125],
                    ];
                    bands[((x + y * 2) / 12 + x / 74) % bands.len()]
                }
            };
            pixels.extend([rgb[2], rgb[1], rgb[0], 255]);
        }
    }
    pixels
}
fn track() -> MediaNowPlaying {
    let mut data = Vec::with_capacity(96 * 96 * 4);
    for y in 0..96 {
        for x in 0..96 {
            let horizon = 56. + (x as f32 * 0.07).cos() * 8.;
            let rgb = if (x - 59) * (x - 59) + (y - 34) * (y - 34) < 18 * 18 {
                [255, 232, 155]
            } else if y as f32 > horizon {
                [29, 34 + (x / 3) as u8, 84 + (y / 2) as u8]
            } else {
                [246, 68 + y as u8, 68 + (x / 2) as u8]
            };
            data.extend([rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    MediaNowPlaying {
        can_seek: true,
        title: "Afterglow".into(),
        artist: "North Sea".into(),
        is_playing: true,
        art_rgba: Some((96, 96, data)),
        timeline: None,
        art_accent: None,
    }
}

fn native_bar(
    locale: &I18nService,
    guard: &mut VelorAppState,
) -> (TopBarController, RenderContext, HostWindow) {
    let bounds = PhysicalRect {
        left: 0,
        top: 0,
        right: W as i32,
        bottom: 1440,
    };
    let mon = MonitorInfo {
        id: core_types::MonitorId(1),
        device_name: "QA".into(),
        bounds,
        work_area: bounds,
        dpi: 192,
        refresh_hz: 60,
        is_primary: true,
        is_hdr: false,
        is_oled_hint: false,
    };
    let stub = PhysicalRect {
        right: 64,
        bottom: 64,
        ..bounds
    };
    let (tx, _rx) = std::sync::mpsc::channel();
    let host = HostWindow::create_no_activate(stub, false, tx).unwrap();
    let gpu = GpuDevice::create_warp(false).unwrap();
    let ctx = crate::ui_surfaces::init_render_context(gpu, &host, &mon, stub, false).unwrap();
    assert!(ctx.overlay.is_some());
    let mut bar = TopBarController::create(&mon, locale, true, guard, &ctx).unwrap();
    bar.active_app = "Velor".into();
    bar.layout_tag = "RU".into();
    bar.clock_text = "Вт, 29 дек.  10:42".into();
    bar.battery_pct = Some(82);
    bar.net_connected = true;
    bar.audio = Some(AudioEndpointSnapshot {
        volume_scalar: 0.62,
        muted: false,
    });
    bar.tray_count = 4;
    bar.compute_zones();
    (bar, ctx, host)
}
fn save(dir: &Path, name: &str) {
    let frame = FRAME.with(|v| v.borrow_mut().take().expect("bar presented"));
    assert_eq!(frame.len(), W * H * 4);
    assert!(frame.as_chunks::<4>().0.iter().any(|p| p[3] > 240));
    std::fs::write(dir.join(format!("{name}.bgra")), frame).unwrap();
}
#[test]
fn export_native_live_pill_frames_when_requested() {
    let Some(target) = std::env::var_os("VELOR_BAR_FRAMES") else {
        return;
    };
    let dir = Path::new(&target);
    let privacy_only = std::env::var_os("VELOR_PRIVACY_ONLY").is_some();
    let locale = I18nService::new("ru", None);
    for key in ["island-min", "island-focus", "island-on"] {
        assert_ne!(locale.text(key), key);
    }
    let cfg = config::VelorConfig {
        layout: core_types::LayoutMode::DualBar,
        pins_imported: true,
        auto_check_updates: false,
        ..Default::default()
    };
    let mut g = VelorAppState::new(cfg, false, &locale);
    let (mut bar, mut ctx, _owner) = native_bar(&locale, &mut g);
    let theme = ThemeConfig::builtin("liquid_glass_dark").unwrap();
    set_levels(&mut g);
    let now = Instant::now();
    for kind in ["light", "dark", "mixed"] {
        bar.island = Island::default();
        bar.contrast = Default::default();
        bar.island.set_media(Some(track()));
        let bg = scene(kind);
        std::fs::write(dir.join(format!("{kind}-input.bgra")), &bg).unwrap();
        assert!(bar.capture.as_mut().unwrap().upload_bgra_fallback(
            &ctx.gpu.context,
            W as u32,
            H as u32,
            &bg
        ));
        bar.step_island(now, 0.016, &g);
        bar.render(2.0, &theme, &g, &mut ctx, &locale);
        if !privacy_only {
            save(dir, &format!("{kind}-compact"));
        }
        let [x, y, w, h] = bar.island.rect().unwrap();
        bar.handle_event(
            HostWindowEvent::LeftClick((x + w * 0.5) as i32, (y + h * 0.5) as i32),
            &mut vec![],
            &locale,
            &g.config,
        );
        for n in 1..=90 {
            bar.step_island(now + Duration::from_millis(n * 16), 0.016, &g);
        }
        assert_eq!(bar.island.deadline(), None);
        assert!(bar.island.rect().unwrap()[2] > w * 2.);
        bar.render(3.44, &theme, &g, &mut ctx, &locale);
        if !privacy_only {
            save(dir, &format!("{kind}-expanded"));
        }
        g.privacy = win_platform::privacy::Usage {
            microphone: true,
            camera: true,
        };
        bar.needs_redraw = false;
        bar.step_island(now + Duration::from_millis(1456), 0.016, &g);
        assert!(bar.needs_redraw);
        bar.render(3.44, &theme, &g, &mut ctx, &locale);
        check_indicators(&bar);
        save(dir, &format!("{kind}-privacy"));
        g.privacy = Default::default();
    }
    if !privacy_only {
        extra_frames(dir, &mut g, &mut bar, &theme, &mut ctx, &locale, now);
    }
}
fn check_indicators(bar: &TopBarController) {
    let &(_, left, right) = bar
        .zones
        .iter()
        .find(|z| z.0 == TopZone::ControlCenter)
        .unwrap();
    FRAME.with(|cell| {
        let frame = cell.borrow();
        let bytes = frame.as_ref().unwrap();
        let ([mic_x, camera_x], _, _) = privacy::placement(
            [left * bar.scale, 0., (right - left) * bar.scale, H as f32],
            bar.scale,
            true,
        );
        for (center, mic) in [(mic_x, true), (camera_x, false)] {
            let x = center.round() as usize;
            let y = H / 2;
            let pos = (y * W + x) * 4;
            let [b, g, r, a] = bytes[pos..pos + 4] else {
                unreachable!()
            };
            assert!(a > 230 && g > b);
            assert!(if mic { r > g } else { g > r });
        }
    });
}
fn set_levels(g: &mut VelorAppState) {
    g.audio_bands = [
        0.32, 0.18, 0.66, 0.52, 0.15, 0.12, 0.26, 0.22, 0.94, 0.29, 0.32, 0.42, 0.15, 0.08, 0.05,
        0.01,
    ];
    g.audio_peak = 0.66;
    g.sound.energy = [0.68, 0.32, 0.12, 0.28];
}

fn extra_frames(
    dir: &Path,
    g: &mut VelorAppState,
    bar: &mut TopBarController,
    theme: &ThemeConfig,
    ctx: &mut RenderContext,
    locale: &I18nService,
    now: Instant,
) {
    g.config.animation_preset = AnimationPreset::ReduceMotion;
    for (name, notice) in [
        (
            "volume",
            Notice::Volume {
                level: 0.62,
                muted: false,
            },
        ),
        ("caps", Notice::Caps(true)),
        ("keyboard", Notice::Layout("RU".into())),
        ("brightness", Notice::Brightness(0.72)),
    ] {
        bar.island.notify(notice, now);
        bar.step_island(now, 0.016, g);
        bar.render(4., theme, g, ctx, locale);
        save(dir, name);
    }
    bar.island = Island::default();
    bar.island.set_expanded(true);
    bar.step_island(now, 0.016, g);
    bar.render(4., theme, g, ctx, locale);
    save(dir, "timer-menu");
    let [x, y, w, h] = bar.island.rect().unwrap();
    bar.island.click(x + w * 0.82, y + h * 0.5, now);
    bar.step_island(now + Duration::from_secs(2), 0.016, g);
    bar.render(6., theme, g, ctx, locale);
    save(dir, "pomodoro");
    bar.island = Island::default();
    for (name, progress, recording) in [
        ("idle", None, false),
        ("download", Some(72), false),
        ("recording", None, true),
    ] {
        g.island_activity = crate::dynamic_island::Activity {
            download_percent: progress,
            recording,
        };
        bar.step_island(now, 0.016, g);
        bar.render(6., theme, g, ctx, locale);
        save(dir, name);
    }
}
