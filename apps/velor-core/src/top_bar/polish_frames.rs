use super::*;
#[test]
fn export_polished_bar_frames() {
    let Some(mut studio) = crate::popup_frames::Studio::new() else {
        return;
    };
    let now = Instant::now();
    studio.guard.config.widgets.note = config::schema::NoteSettings {
        enabled: true,
        text: "Заметка · обзор дизайна".into(),
    };
    for kind in crate::popup_frames::KINDS {
        for (name, volume, muted) in [
            ("mute", 0., true),
            ("half", 0.5, false),
            ("full", 1., false),
            ("disabled", 0.5, false),
        ] {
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
                volume_scalar: volume,
                muted,
            });
            if name == "disabled" {
                bar.shell_buttons = [false, false];
            }
            bar.compute_zones();
            if name == "disabled" {
                assert!(
                    bar.zones
                        .iter()
                        .all(|z| !matches!(z.0, TopZone::Desktops | TopZone::Notifications))
                );
            }
            bar.island
                .set_media(Some(crate::island_popup::frames::track(now, true)));
            bar.step_island(now, 0., &studio.guard);
            let size = bar.dcomp.size();
            studio.background(bar.capture.as_mut().unwrap(), size, kind, "bar");
            bar.render(
                0.,
                &crate::popup_frames::theme(kind),
                &studio.guard,
                &mut studio.ctx,
                &studio.locale,
            );
            studio.save(size, kind, &format!("bar-speaker-{name}"));
        }
    }
}
