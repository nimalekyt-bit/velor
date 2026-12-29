use super::*;
use crate::detector::classify;
use core_types::PhysicalRect;
use win_platform::window_tracker::presentation::{Layer, WindowFlags};
use windows::Win32::UI::WindowsAndMessaging::{
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_OVERLAPPEDWINDOW,
    WS_POPUP,
};
const A: MonitorId = MonitorId(7);
const B: MonitorId = MonitorId(9);
fn window(class: &str) -> WindowProbe {
    let screen = PhysicalRect {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1080,
    };
    WindowProbe {
        hwnd: 12,
        pid: std::process::id() + 1,
        monitor: B,
        screen,
        window: screen,
        client_covers: true,
        flags: WindowFlags {
            class: class.into(),
            style: WS_POPUP.0,
            ..Default::default()
        },
    }
}
fn sample(probe: &WindowProbe, exe: &str, d3d: bool, fg: bool) -> FullscreenSignal {
    classify(probe, Some(exe.into()), &ProcessRules::default(), d3d, fg)
}
#[test]
fn overlays_never_arm_either_detector_even_after_a_long_dwell() {
    let mut cases = vec![];
    for ex in [WS_EX_TRANSPARENT, WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE] {
        let mut w = window("Overlay");
        w.flags.ex_style = ex.0;
        cases.push((w, "any.exe"));
    }
    for layer in [Layer::Alpha(180), Layer::ColorKey, Layer::PerPixelOrUnknown] {
        let mut w = window("Overlay");
        w.flags.ex_style = WS_EX_LAYERED.0;
        w.flags.layer = layer;
        cases.push((w, "any.exe"));
    }
    let mut cloaked = window("UnityWndClass");
    cloaked.flags.cloaked = true;
    cases.push((cloaked, "game.exe"));
    let mut own = window("Other");
    own.pid = std::process::id();
    cases.push((own, "other.exe"));
    let mut owned = window("Popup");
    owned.flags.owned = true;
    cases.push((owned, "other.exe"));
    for (class, exe) in [
        ("Qt661QWindowIcon", "telegram.exe"),
        ("Qt6QWindowPopupDropShadow", "other.exe"),
        ("Chrome_WidgetWin_1", "discord.exe"),
        ("Windows.UI.Core.CoreWindow", "screenclippinghost.exe"),
        ("Xaml", "photos.exe"),
        ("Capture", "sharex.exe"),
        ("StartupSplash", "app.exe"),
        ("VelorDockHostWindow", "velor.exe"),
        ("WorkerW", "explorer.exe"),
        ("Shell_SecondaryTrayWnd", "explorer.exe"),
    ] {
        cases.push((window(class), exe));
    }
    let now = Instant::now();
    for (probe, exe) in cases {
        for fg in [false, true] {
            let s = sample(&probe, exe, false, fg);
            let mut track = Track::default();
            assert!(
                !s.active
                    && !track.observe(&s, now)
                    && !track.observe(&s, now + Duration::from_secs(3)),
                "{}",
                probe.flags.class
            );
            assert!(track.pending.is_none());
        }
    }
}

#[test]
fn d3d_opaque_game_and_f11_pause_only_the_presenting_output() {
    for (class, exe, d3d) in [
        ("Custom", "game.exe", true),
        ("UnityWndClass", "game.exe", false),
        ("UnrealWindow", "game.exe", false),
        ("Chrome_WidgetWin_1", "chrome.exe", false),
        ("MozillaWindowClass", "firefox.exe", false),
    ] {
        let now = Instant::now();
        let mut state = GameGuardMonitorState::default();
        let mut probe = window(class);
        if d3d {
            probe.window.right -= 100;
            probe.client_covers = false;
        }
        if exe == "chrome.exe" {
            probe.flags.style = WS_OVERLAPPEDWINDOW.0;
        }
        let s = sample(&probe, exe, d3d, true);
        assert!(s.active && s.immediate);
        let id = s.monitor.unwrap();
        assert!(state.tracks.entry(id).or_default().observe(&s, now));
        assert!(!state.is_paused(A) && state.is_paused(B));
        let exit = FullscreenSignal::inactive("alt-tab");
        let track = state.tracks.get_mut(&id).unwrap();
        assert!(!track.observe(&exit, now));
        assert!(!track.observe(&s, now + EXIT / 2));
        assert!(track.paused);
        assert!(!track.observe(&exit, now + EXIT));
        assert!(track.observe(&exit, now + EXIT * 2));
        assert!(!state.any_paused());
        if d3d {
            assert!(!sample(&probe, exe, true, false).active);
        }
    }
}

#[test]
fn unknown_opaque_borderless_requires_one_stable_window_and_has_an_exit_grace_period() {
    let now = Instant::now();
    let mut probe = window("CustomGame");
    probe.flags.ex_style = WS_EX_LAYERED.0;
    let mut s = sample(&probe, "other.exe", false, true);
    let mut state = GameGuardMonitorState::default();
    assert!(!state.tracks.entry(B).or_default().observe(&s, now));
    assert_eq!(state.deadline(), Some(now + ENTER));
    let track = state.tracks.get_mut(&B).unwrap();
    s.source += 1;
    assert!(!track.observe(&s, now + ENTER));
    assert!(!track.observe(
        &FullscreenSignal::inactive("switch"),
        now + ENTER + ENTER / 2
    ));
    assert!(!track.paused);
    assert!(!track.observe(&s, now + ENTER * 2));
    assert!(track.observe(&s, now + ENTER * 3));
    assert!(state.is_paused(B) && !state.is_paused(A));
    state.update(
        &[],
        &ProcessRules::default(),
        now + ENTER * 4,
        true,
        &s,
        |_, _, _| {},
    );
    assert!(!state.any_paused());
}

#[test]
fn user_rules_have_priority_and_a_normal_maximized_browser_is_not_f11() {
    let mut w = window("Chrome_WidgetWin_1");
    w.flags.style = WS_OVERLAPPEDWINDOW.0;
    w.client_covers = false;
    assert!(!sample(&w, "chrome.exe", false, true).active);
    let mut rules = ProcessRules {
        force_pause: vec!["Game.exe".into()],
        ..Default::default()
    };
    assert!(classify(&w, Some("game.exe".into()), &rules, false, true).immediate);
    rules.force_ignore.push("GAME.exe".into());
    assert!(!classify(&w, Some("game.exe".into()), &rules, true, true).active);
}

#[test]
fn video_does_not_pause_the_free_output_and_disabling_clears_state() {
    let mut state = GameGuardMonitorState::default();
    state.set_paused(A, true);
    state.set_paused(B, true);
    assert!(state.is_paused(A) && state.is_paused(B));
    state.set_paused(A, false);
    assert!(!state.is_paused(A) && state.is_paused(B));
    state.clear();
    assert!(!state.any_paused());
}

#[test]
fn foreground_dwell_survives_a_brief_alt_tab_and_releases_on_a_persistent_overlay() {
    let probe = window("Generic");
    let mon = MonitorInfo {
        id: B,
        device_name: "DISPLAY2".into(),
        bounds: probe.screen,
        work_area: probe.screen,
        dpi: 96,
        refresh_hz: 60,
        is_primary: true,
        is_hdr: false,
        is_oled_hint: false,
    };
    let mut state = GameGuardMonitorState::default();
    let now = Instant::now();
    let mut commits = Vec::new();
    let mut update = |time, signal: &FullscreenSignal| {
        state.update(
            std::slice::from_ref(&mon),
            &ProcessRules::default(),
            now + time,
            false,
            signal,
            |id, on, s| commits.push((id, on, s.reason)),
        );
    };
    let movie = sample(&probe, "game.exe", false, true);
    let overlay = sample(&probe, "telegram.exe", false, true);
    update(Duration::ZERO, &movie);
    update(ENTER / 2, &overlay);
    update(ENTER * 2, &overlay);
    update(ENTER * 3, &movie);
    update(ENTER * 4, &movie);
    update(ENTER * 5, &overlay);
    update(ENTER * 5 + EXIT / 2, &movie);
    update(ENTER * 6, &overlay);
    update(ENTER * 6 + EXIT, &overlay);
    assert_eq!(
        commits,
        [(B, true, "borderless"), (B, false, "media-or-capture")]
    );
    assert!(!state.is_paused(B));
}
