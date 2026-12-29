use super::*;
use tray_widgets::media_smtc::{MediaNowPlaying, Timeline};
pub(crate) fn track(now: Instant, timeline: bool) -> MediaNowPlaying {
    let mut art = vec![];
    for y in 0..96 {
        for x in 0..96 {
            let u = x as f32 / 95.;
            let v = y as f32 / 95.;
            let light = ((u - 0.3).powi(2) + (v - 0.3).powi(2)).sqrt();
            let ridge = (v - (0.64 + 0.08 * (u * 8.).sin())).abs();
            let color = if ridge < 0.07 {
                [0.9, 0.57, 0.48]
            } else {
                [
                    0.24 + u * 0.43,
                    0.29 + v * 0.40,
                    (0.88 - light * 0.3).max(0.25),
                ]
            };
            art.extend(color.map(|c| (c * 255.) as u8));
            art.push(255);
        }
    }
    MediaNowPlaying {
        can_seek: true,
        title: "Вечерний свет".into(),
        artist: "Velor · Demo".into(),
        is_playing: true,
        art_rgba: Some((96, 96, art)),
        art_accent: Some([0.40, 0.62, 0.95]),
        timeline: timeline.then_some(Timeline {
            position: Duration::from_secs(72),
            duration: Duration::from_secs(222),
            sampled_at: now,
        }),
    }
}
#[test]
fn export_island_card_frames() {
    let Some(mut studio) = crate::popup_frames::Studio::new() else {
        return;
    };
    let now = Instant::now();
    for kind in crate::popup_frames::KINDS {
        for (name, timeline, timer) in [
            ("media", true, false),
            ("fallback", false, false),
            ("timer", false, true),
        ] {
            let mut island = Island::default();
            island.set_media(Some(track(now, timeline)));
            island.set_expanded(true);
            if timer {
                island.show_timer();
                island.start_timer(Preset::Focus, now);
            }
            island.tick(now, 0., true, [0., 0., 1200., 52.], 2., &[0.; 16]);
            for _ in 0..240 {
                island.tick(now, 1. / 120., false, [0., 0., 1200., 52.], 2., &[0.4; 16]);
            }
            island.sync_art(&studio.ctx.gpu);
            for fraction in [0.20, 0.55, 0.85, 1.] {
                if name != "media" && fraction < 1. {
                    continue;
                }
                let mut popup = IslandPopup::open(
                    &studio.mon,
                    PhysicalRect {
                        left: 1150,
                        top: 2,
                        right: 1326,
                        bottom: 44,
                    },
                    &island,
                    &mut studio.guard,
                    &studio.ctx,
                )
                .unwrap();
                let h = layout::height(timer);
                for _ in 0..300 {
                    popup.motion.tick(
                        1. / 120.,
                        false,
                        false,
                        WIDTH,
                        h,
                        island.accent(),
                        true,
                        None,
                        None,
                    );
                    if fraction < 1. && (popup.motion.height.value - 22.) / (h - 22.) >= fraction {
                        break;
                    }
                }
                let size = popup.surface.size();
                studio.background(popup.capture.as_mut().unwrap(), size, kind, "card");
                popup.render(&island, now, &studio.guard, &mut studio.ctx, &studio.locale);
                studio.save_translucent(
                    size,
                    kind,
                    &format!("card-{name}-{}", (fraction * 100.) as u32),
                );
            }
        }
    }
}
