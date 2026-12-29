use super::*;

const BAR: [f32; 4] = [480., 0., 960., 26.];

fn song(playing: bool) -> MediaNowPlaying {
    MediaNowPlaying {
        title: "Midnight".into(),
        artist: "Velor".into(),
        is_playing: playing,
        art_rgba: None,
        art_accent: Some([1., 0.4, 0.1]),
    }
}

fn advance_frames(island: &mut Island, now: Instant, count: u32) {
    for i in 0..count {
        island.tick(
            now + Duration::from_millis(16 * u64::from(i)),
            0.016,
            false,
            BAR,
            1.,
            &[0.; 16],
        );
    }
}

#[test]
fn settled_and_paused_pills_do_not_wake_the_loop() {
    let mut island = Island::default();
    let now = Instant::now();
    assert!(island.tick(now, 0.016, false, BAR, 1., &[0.; 16]));
    assert_eq!(island.deadline(), None);
    for playing in [true, false] {
        island.set_media(Some(song(playing)));
        advance_frames(&mut island, now, 90);
        island.set_media(Some(song(playing)));
        assert!(!island.tick(
            now + Duration::from_secs(2),
            0.016,
            false,
            BAR,
            1.,
            &[0.; 16]
        ));
        assert_eq!(island.deadline(), None);
    }
}

#[test]
fn a_morph_can_reverse_without_teleporting_and_reduce_motion_cancels_all_frames() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(true)));
    advance_frames(&mut island, now, 1);
    island.set_expanded(true);
    advance_frames(&mut island, now, 4);
    let width = island.rect().unwrap()[2];
    assert!((89.0..343.).contains(&width));
    assert!(island.deadline().is_some());
    island.set_expanded(false);
    assert_eq!(island.rect().unwrap()[2], width);
    island.tick(now, 0.001, false, BAR, 1., &[0.; 16]);
    assert!((island.rect().unwrap()[2] - width).abs() < 5.);
    island.tick(now, 0.016, true, BAR, 1., &[0.91; 16]);
    assert_eq!(island.rect().unwrap()[2], 88.);
    assert_eq!(island.levels, [0; 5]);
    assert_eq!(island.deadline(), None);
}

#[test]
fn a_notice_expires_once_and_does_not_forget_the_player() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(true)));
    island.set_expanded(true);
    for notice in [
        Notice::Layout("RU".into()),
        Notice::Caps(true),
        Notice::Brightness(0.7),
        Notice::Volume {
            level: 0.8,
            muted: false,
        },
    ] {
        island.notify(notice, now);
        island.tick(now, 0.016, true, BAR, 1., &[0.; 16]);
        assert_eq!(island.page(), Page::Osd);
        assert_eq!(island.deadline(), Some(now + OSD_HOLD));
    }
    assert!(island.tick(now + OSD_HOLD, 0.016, true, BAR, 1., &[0.; 16]));
    assert_eq!(island.page(), Page::Player);
    assert_eq!(island.rect().unwrap()[2], 344.);
    assert_eq!(island.deadline(), None);
}

#[test]
fn pomodoro_observes_wall_time_across_sleep_pause_and_break() {
    let mut timer = Timer::default();
    let now = Instant::now();
    timer.start(Preset::Focus, now);
    let sec = Duration::from_secs(1);
    assert_eq!(timer.deadline(now), Some(now + sec));
    timer.toggle(now + Duration::from_millis(450));
    assert_eq!(timer.deadline(now), None);
    timer.toggle(now + sec * 10);
    assert_eq!(
        timer.deadline(now),
        Some(now + Duration::from_millis(10550))
    );
    timer.update(now + sec * 1520);
    assert_eq!(timer.mode, Some(Preset::Break));
    assert_eq!(timer.seconds, 290);
    timer.update(now + sec * 2000);
    assert_eq!(timer.seconds, 0);
    assert_eq!(timer.deadline(now), None);
}

#[test]
fn click_targets_match_the_expanded_player_at_fractional_dpi() {
    let mut island = Island::default();
    let now = Instant::now();
    let scale = 1.5;
    island.set_media(Some(song(false)));
    island.set_expanded(true);
    island.tick(now, 0., true, [0., 0., 960., 39.], scale, &[0.; 16]);
    let [x, y, w, h] = island.rect().unwrap();
    assert!(!island.hit(x, y));
    assert!(!island.hit(x + w + 1., y + h * 0.5));
    for (offset, action) in [
        (90., Action::Previous),
        (66., Action::PlayPause),
        (42., Action::Next),
    ] {
        assert_eq!(
            island.click(x + w - offset * scale, y + h * 0.5, now),
            Some(action)
        );
    }
    island.click(x + w - 18. * scale, y + h * 0.5, now);
    assert_eq!(island.page(), Page::Presets);
}

#[test]
fn external_producers_only_invalidate_changed_values() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_activity(Some(42), false);
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Download);
    island.set_activity(Some(42), false);
    assert!(!island.tick(now, 0., true, BAR, 1., &[0.; 16]));
    island.set_activity(Some(42), true);
    assert!(island.tick(now, 0., true, BAR, 1., &[0.; 16]));
    assert_eq!(island.page(), Page::Recording);
    assert_eq!(island.deadline(), None);
}

#[test]
fn active_audio_is_sampled_only_from_the_supplied_bands() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(true)));
    let mut bands = [0.; 16];
    bands[9] = 0.5;
    island.tick(now, 0.016, false, BAR, 1., &bands);
    assert_eq!(island.levels, [0, 0, 0, 8, 0]);
    assert_eq!(island.deadline(), None);
    assert!(!island.tick(now, 0.016, false, BAR, 1., &bands));
    assert!(island.tick(now, 0.016, false, BAR, 1., &[0.; 16]));
    assert_eq!(island.deadline(), None);
}

#[test]
fn cover_change_crossfades_from_the_current_color_and_returns_to_rest() {
    let now = Instant::now();
    let mut island = Island::default();
    island.set_media(Some(song(true)));
    advance_frames(&mut island, now, 1);
    let from = island.accent();
    let mut next = song(true);
    next.art_rgba = Some((1, 1, vec![32, 90, 243, 255]));
    next.art_accent = None;
    island.set_media(Some(next));
    assert_eq!(island.accent(), from);
    let to = island.media().unwrap().art_accent.unwrap();
    advance_frames(&mut island, now, 4);
    assert!(island.accent()[0] < from[0] && island.accent()[0] > to[0]);
    assert!(island.deadline().is_some());
    advance_frames(&mut island, now, 90);
    assert_eq!(island.accent(), to);
    assert_eq!(island.deadline(), None);
}

#[test]
fn native_controls_support_start_pause_resume_cancel_and_restore_idle() {
    let mut island = Island::default();
    let now = Instant::now();
    let click = |i: &mut Island, offset: f32, when: Instant| {
        let [x, y, _, h] = i.rect().unwrap();
        assert!(i.click(x + offset, y + h * 0.5, when).is_none());
        i.tick(when, 0., true, BAR, 1., &[0.; 16]);
    };
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    click(&mut island, 26., now);
    assert_eq!(island.page(), Page::Presets);
    click(&mut island, 65., now);
    assert_eq!(island.timer.seconds, 300);
    let sec = Duration::from_secs(1);
    assert_eq!(island.deadline(), Some(now + sec));
    click(&mut island, 167., now + sec * 10);
    assert_eq!(island.timer.seconds, 290);
    assert_eq!(island.deadline(), None);
    click(&mut island, 167., now + sec * 51);
    assert_eq!(island.timer.seconds, 290);
    assert_eq!(island.deadline(), Some(now + sec * 52));
    click(&mut island, 191., now + sec * 54);
    assert_eq!(island.page(), Page::Idle);
    assert_eq!(island.deadline(), None);
}

#[test]
fn a_tight_layout_skips_invisible_work_and_never_intercepts_adjacent_zones() {
    let mut island = Island::default();
    island.set_media(Some(song(true)));
    let now = Instant::now();
    let gap = [500., 0., 65., 26.];
    island.tick(now, 0.016, false, gap, 1., &[0.; 16]);
    island.set_expanded(true);
    island.tick(now, 0.016, false, gap, 1., &[0.; 16]);
    assert_eq!(island.deadline(), None);
    assert!(!island.hit(499., 13.) && !island.hit(566., 13.));
    let hidden = [500., 0., 55., 26.];
    assert!(island.tick(now, 0.016, false, hidden, 1., &[0.; 16]));
    assert!(island.rect().is_none());
    assert!(!island.hit(520., 13.));
    assert_eq!(island.deadline(), None);
}
