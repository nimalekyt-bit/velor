use super::*;

const BAR: [f32; 4] = [480., 0., 960., 26.];

fn song(playing: bool) -> MediaNowPlaying {
    MediaNowPlaying {
        can_seek: true,
        title: "Midnight".into(),
        artist: "Velor".into(),
        is_playing: playing,
        art_rgba: None,
        timeline: None,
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
        if playing {
            assert_eq!(island.deadline(), None);
        } else {
            // One scheduled transition returns the paused pill to idle, then sleeps forever.
            assert!(island.deadline().is_some());
            island.tick(
                now + PAUSE_IDLE_DELAY + Duration::from_secs(1),
                0.016,
                false,
                BAR,
                1.,
                &[0.; 16],
            );
            advance_frames(
                &mut island,
                now + PAUSE_IDLE_DELAY + Duration::from_secs(1),
                90,
            );
            assert_eq!(island.page(), Page::Idle);
            assert_eq!(island.deadline(), None);
        }
    }
}

#[test]
fn a_morph_can_reverse_without_teleporting_and_reduce_motion_cancels_all_frames() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(true)));
    advance_frames(&mut island, now, 1);
    island.notify(
        Notice::Volume {
            level: 0.6,
            muted: false,
        },
        now,
    );
    advance_frames(&mut island, now, 4);
    let width = island.rect().unwrap()[2];
    assert!((77.0..164.).contains(&width));
    assert!(island.deadline().is_some());
    island.tick(now, 0.016, true, BAR, 1., &[0.91; 16]);
    assert_eq!(island.rect().unwrap()[2], 164.);
    assert_eq!(island.levels, [0; 5]);
    assert_eq!(island.deadline(), Some(now + OSD_HOLD));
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
    assert_eq!(island.rect().unwrap()[2], 76.);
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
fn compact_click_opens_the_card_without_squeezing_media_controls_into_the_bar() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(false)));
    island.tick(now, 0., true, [0., 0., 960., 39.], 1.5, &[0.; 16]);
    let [x, y, w, h] = island.rect().unwrap();
    assert!(!island.hit(x, y));
    assert!(!island.hit(x + w + 1., y + h * 0.5));
    assert_eq!(island.click(x + w * 0.5, y + h * 0.5, now), None);
    assert!(island.expanded());
    island.tick(now, 0., true, [0., 0., 960., 39.], 1.5, &[0.; 16]);
    assert_eq!(island.rect().unwrap()[2], 76. * 1.5);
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
    advance_frames(&mut island, now, 180);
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
    let sec = Duration::from_secs(1);
    island.show_timer();
    island.start_timer(Preset::Five, now);
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.timer.seconds, 300);
    assert_eq!(island.deadline(), Some(now + sec));
    island.toggle_timer(now + sec * 10);
    island.tick(now + sec * 10, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.timer.seconds, 290);
    assert_eq!(island.deadline(), None);
    island.toggle_timer(now + sec * 51);
    island.tick(now + sec * 51, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.deadline(), Some(now + sec * 52));
    island.reset_timer();
    island.set_expanded(false);
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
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
    for n in 0..180 {
        island.tick(
            now + Duration::from_millis(n * 8),
            0.008,
            false,
            gap,
            1.,
            &[0.; 16],
        );
    }
    assert_eq!(island.deadline(), None);
    assert!(!island.hit(499., 13.) && !island.hit(566., 13.));
    let hidden = [500., 0., 50., 26.];
    assert!(island.tick(now, 0.016, false, hidden, 1., &[0.; 16]));
    assert!(island.rect().is_none());
    assert!(!island.hit(520., 13.));
    assert_eq!(island.deadline(), None);
}

#[test]
fn paused_media_returns_island_to_idle_after_grace_period() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(false)));
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Player);
    assert_eq!(island.deadline(), Some(now + PAUSE_IDLE_DELAY));
    island.tick(now + PAUSE_IDLE_DELAY, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Idle);
    assert_eq!(island.deadline(), None);
    // Resuming playback immediately wakes back into the player pill.
    island.set_media(Some(song(true)));
    island.tick(
        now + PAUSE_IDLE_DELAY + Duration::from_secs(1),
        0.,
        true,
        BAR,
        1.,
        &[0.; 16],
    );
    assert_eq!(island.page(), Page::Player);
}

#[test]
fn custom_timer_adjusts_before_and_during_run() {
    let mut island = Island::default();
    let now = Instant::now();
    island.show_timer();
    island.adjust_timer(5 * 60, now);
    assert_eq!(island.timer_view().preset_seconds, 30 * 60);
    island.adjust_timer(-60, now);
    assert_eq!(island.timer_view().preset_seconds, 29 * 60);
    island.toggle_timer(now);
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    assert!(island.timer_view().running);
    assert_eq!(island.timer_view().seconds, 29 * 60);
    island.adjust_timer(60, now + Duration::from_secs(10));
    island.tick(now + Duration::from_secs(10), 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.timer_view().seconds, 29 * 60 + 50);
    island.reset_timer();
    assert!(!island.timer_view().running);
    assert_eq!(island.timer_view().preset_seconds, 25 * 60);
}

#[test]
fn playing_music_keeps_player_pill_and_splits_timer_ring_once() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(true)));
    island.toggle_timer(now);
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Player);
    assert_eq!(island.secondary().0, 3);
    // Once music pauses past the grace delay, the timer takes the main pill
    // without duplicating itself in the satellite bubble.
    island.set_media(Some(song(false)));
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    island.tick(now + PAUSE_IDLE_DELAY, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Timer);
    assert_eq!(island.secondary().0, 0);
}

#[test]
fn clicking_orb_opens_timer_and_clicking_main_opens_player() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(true)));
    island.toggle_timer(now);
    for _ in 0..120 {
        island.tick(now, 1. / 120., false, BAR, 1., &[0.; 16]);
    }
    let [ox, oy, _, _] = island.orb();
    assert!(island.hit_orb(ox, oy));
    island.click(ox, oy, now);
    assert!(island.expanded());
    assert!(island.timer_page());

    let [mx, my, mw, mh] = island.rect().unwrap();
    island.click(mx + mw * 0.5, my + mh * 0.5, now);
    assert!(island.expanded());
    assert!(!island.timer_page());
}

#[test]
fn swap_activities_moves_timer_to_main_and_music_to_orb() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(true)));
    island.toggle_timer(now);
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Player);
    assert_eq!(island.secondary().0, 3);
    assert!(island.swap_activities());
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Timer);
    assert_eq!(island.secondary().0, 1);
}

#[test]
fn timer_completion_merges_satellite_and_raises_done_alert() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_media(Some(song(true)));
    island.adjust_timer(-25 * 60, now); // clamps to 10s
    island.toggle_timer(now);
    for _ in 0..120 {
        island.tick(now, 1. / 120., false, BAR, 1., &[0.; 16]);
    }
    assert_eq!(island.secondary().0, 3);
    let done = now + Duration::from_secs(10);
    island.tick(done, 0.016, false, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Osd);
    assert_eq!(island.secondary().0, 0);
    assert!(island.take_chime());
    // Dismissing the completion alert clears the finished timer and returns to music.
    let [mx, my, mw, mh] = island.rect().unwrap();
    island.click(mx + mw * 0.5, my + mh * 0.5, done);
    island.tick(done, 0.016, false, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Player);
    assert!(!island.timer_view().active);
}

#[test]
fn privacy_dots_and_battery_alert_trigger_cleanly() {
    let mut island = Island::default();
    let now = Instant::now();
    island.set_privacy(true, true);
    assert!(island.cam_active && island.mic_active);
    island.notify(
        Notice::Battery {
            pct: 18,
            charging: false,
        },
        now,
    );
    island.tick(now, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Osd);
    assert!((island.rect().unwrap()[2] - 168.).abs() < 0.5);
    island.tick(now + OSD_HOLD, 0., true, BAR, 1., &[0.; 16]);
    assert_eq!(island.page(), Page::Idle);
}
