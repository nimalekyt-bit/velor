use super::*;
use crate::popup_frames::Studio;
use std::time::Duration;
const BANDS: [f32; 16] = [
    0.1, 0.2, 0.6, 0.8, 0.4, 0.2, 0.1, 0.5, 0.9, 0.7, 0.2, 0.4, 0.8, 0.3, 0.2, 0.1,
];
fn bar(studio: &mut Studio, kind: &str) -> TopBarController {
    studio.guard.config.animation_preset = config::AnimationPreset::MacOs;
    studio.guard.config.widgets.note = config::schema::NoteSettings {
        enabled: true,
        text: "Заметка · обзор".into(),
    };
    let mut bar = TopBarController::create(
        &studio.mon,
        &studio.locale,
        true,
        &mut studio.guard,
        &studio.ctx,
    )
    .unwrap();
    bar.desktops = win_platform::virtual_desktop::Status {
        current: Some(2),
        count: Some(4),
    };
    bar.active_app = "Velor".into();
    bar.widgets.sync(&studio.guard.config.widgets.note);
    bar.audio = Some(AudioEndpointSnapshot {
        volume_scalar: 0.5,
        muted: false,
    });
    bar.compute_zones();
    let size = bar.dcomp.size();
    studio.background(bar.capture.as_mut().unwrap(), size, kind, "bar");
    bar
}
fn capture(studio: &mut Studio, bar: &mut TopBarController, kind: &str, name: &str, time: f32) {
    bar.render(
        time,
        &crate::popup_frames::theme(kind),
        &studio.guard,
        &mut studio.ctx,
        &studio.locale,
    );
    let [x, _, w, _] = bar.island.rect().unwrap();
    let size = bar.dcomp.size();
    std::fs::write(
        studio.path.join(format!("{kind}-{name}-region.txt")),
        format!(
            "{} 0 {} {}",
            (x - 50.).max(0.) as u32,
            (w + 160.) as u32,
            size.1
        ),
    )
    .unwrap();
    std::fs::write(
        studio.path.join(format!("{kind}-{name}-state.json")),
        format!(
            "{{\"split\":{},\"glow\":{}}}",
            bar.island.optics()[3],
            bar.island.optics()[1]
        ),
    )
    .unwrap();
    studio.save(size, kind, name);
}
#[test]
fn export_split_bubble_and_state_rim_frames() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let now = Instant::now();
    for kind in crate::popup_frames::KINDS {
        let mut bar = bar(&mut studio, kind);
        for pair in ["timer", "recording"] {
            for target in [0., 0.4, 0.8, 1.] {
                bar.island = Island::default();
                bar.island
                    .set_media(Some(crate::island_popup::frames::track(now, true)));
                let slot = bar.island_slot(false);
                bar.island.tick(now, 0., true, slot, bar.scale, &BANDS);
                if pair == "timer" {
                    bar.island
                        .start_timer(crate::dynamic_island::Preset::Focus, now);
                } else {
                    bar.island.set_activity(None, true);
                }
                for n in 0..300 {
                    bar.island.tick(
                        now + Duration::from_millis(n * 8),
                        if target == 0. { 0. } else { 0.008 },
                        false,
                        slot,
                        bar.scale,
                        &BANDS,
                    );
                    if target < 1. && bar.island.optics()[3] >= target {
                        break;
                    }
                }
                capture(
                    &mut studio,
                    &mut bar,
                    kind,
                    &format!("split-music-{pair}-{}", (target * 100.) as u32),
                    0.8,
                );
            }
        }
        for name in [
            "idle",
            "music",
            "recording",
            "focus",
            "download",
            "hover",
            "volume",
            "brightness",
            "caps",
            "keyboard",
            "reduce-motion",
        ] {
            bar.island = Island::default();
            let reduced = configure(&mut bar.island, name, now);
            let slot = bar.island_slot(false);
            for n in 0..24 {
                bar.island.tick(
                    now + Duration::from_millis(n * 8),
                    0.008,
                    reduced,
                    slot,
                    bar.scale,
                    &BANDS,
                );
            }
            if reduced {
                check_reduced(&bar.island);
            }
            studio.guard.audio_peak = if name == "music" { 0.8 } else { 0. };
            studio.guard.sound.energy[0] = 0.8;
            studio.guard.config.animation_preset = if reduced {
                AnimationPreset::ReduceMotion
            } else {
                AnimationPreset::MacOs
            };
            capture(&mut studio, &mut bar, kind, &format!("rim-{name}"), 0.32);
        }
    }
}

fn configure(island: &mut Island, name: &str, now: Instant) -> bool {
    let mut reduced = false;
    match name {
        "music" => island.set_media(Some(crate::island_popup::frames::track(now, true))),
        "recording" => island.set_activity(None, true),
        "focus" => island.start_timer(crate::dynamic_island::Preset::Focus, now),
        "download" => island.set_activity(Some(72), false),
        "hover" => island.set_hovered(true),
        "volume" => island.notify(
            Notice::Volume {
                level: 0.62,
                muted: false,
            },
            now,
        ),
        "brightness" => island.notify(Notice::Brightness(0.72), now),
        "caps" => island.notify(Notice::Caps(true), now),
        "keyboard" => island.notify(Notice::Layout("RU".into()), now),
        "reduce-motion" => {
            island.set_media(Some(crate::island_popup::frames::track(now, true)));
            island.set_activity(None, true);
            reduced = true;
        }
        _ => {}
    }
    reduced
}

fn check_reduced(island: &Island) {
    assert_eq!(island.optics()[1], 0.);
    assert_eq!(island.optics()[3], 0.);
    assert_eq!(island.deadline(), None);
}
